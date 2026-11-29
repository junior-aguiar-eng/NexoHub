//! Motor documental Office local (Word/Excel/PowerPoint <-> PDF) via LibreOffice headless isolado.

use crate::capabilities::runtime_root;
use crate::error::{CoreError, CoreResult, ErrorCode};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static OFFICE_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn configure_office_dir(path: PathBuf) {
    let _ = OFFICE_DIR_OVERRIDE.set(path);
}

const MAX_OFFICE_INPUT_BYTES: usize = 128 * 1024 * 1024;
const MAX_OFFICE_OUTPUT_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 10_000;
const MAX_ZIP_UNCOMPRESSED_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ZIP_EXPANSION_RATIO: u64 = 100;
const SOFFICE_TIMEOUT_SECS: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OfficeConversionKind {
    WordToPdf,
    ExcelToPdf,
    PowerPointToPdf,
    PdfToPowerPoint,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertOfficeRequest {
    pub project_path: Option<String>,
    pub kind: OfficeConversionKind,
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertOfficeResult {
    pub file_name: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub output_bytes_len: usize,
    pub duration_ms: u64,
}

fn read_u16_le(slice: &[u8]) -> Option<u16> {
    if slice.len() < 2 {
        return None;
    }
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(slice: &[u8]) -> Option<u32> {
    if slice.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn has_unsafe_archive_path(raw_name: &str) -> bool {
    if raw_name.is_empty()
        || raw_name.starts_with('/')
        || raw_name.starts_with('\\')
        || raw_name.contains('\0')
        || raw_name.contains(':')
    {
        return true;
    }
    raw_name.split(['/', '\\']).any(|segment| segment == "..")
}

fn read_u16_le_from_slice(slice: &[u8]) -> u16 {
    u16::from_le_bytes([slice[0], slice[1]])
}

fn read_u32_le_from_slice(slice: &[u8]) -> u32 {
    u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
}

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    crc = !crc;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

struct ZipEntryMeta {
    name: String,
    compression_method: u16,
    crc32: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    local_header_offset: u64,
    #[cfg_attr(not(unix), allow(dead_code))]
    unix_mode: u16,
    is_dir: bool,
}

struct BitReader<'a, R: std::io::Read> {
    inner: &'a mut R,
    remaining: u64,
    bit_buf: u32,
    bit_count: u8,
}

impl<'a, R: std::io::Read> BitReader<'a, R> {
    fn new(inner: &'a mut R, compressed_size: u64) -> Self {
        Self {
            inner,
            remaining: compressed_size,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn ensure_bits(&mut self, n: u8) -> CoreResult<()> {
        while self.bit_count < n {
            if self.remaining == 0 {
                return Err(CoreError::new(
                    ErrorCode::IntegrityViolation,
                    "Fluxo comprimido ZIP truncado antes do fim esperado.",
                ));
            }
            let mut byte = [0u8; 1];
            std::io::Read::read_exact(self.inner, &mut byte).map_err(|_| {
                CoreError::new(
                    ErrorCode::IntegrityViolation,
                    "Falha ao ler dados comprimidos do arquivo ZIP.",
                )
            })?;
            self.remaining -= 1;
            self.bit_buf |= u32::from(byte[0]) << self.bit_count;
            self.bit_count += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> CoreResult<u32> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let val = self.bit_buf & ((1u32 << n) - 1);
        self.bit_buf >>= n;
        self.bit_count -= n;
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        let discard = self.bit_count & 7;
        self.bit_buf >>= discard;
        self.bit_count -= discard;
    }

    fn read_exact_aligned(&mut self, out: &mut [u8]) -> CoreResult<()> {
        let mut idx = 0;
        while idx < out.len() && self.bit_count >= 8 {
            out[idx] = (self.bit_buf & 0xFF) as u8;
            self.bit_buf >>= 8;
            self.bit_count -= 8;
            idx += 1;
        }
        let needed = (out.len() - idx) as u64;
        if needed > self.remaining {
            return Err(CoreError::new(
                ErrorCode::IntegrityViolation,
                "Bloco Deflate sem compressão excede o tamanho comprimido.",
            ));
        }
        if needed > 0 {
            std::io::Read::read_exact(self.inner, &mut out[idx..]).map_err(|_| {
                CoreError::new(
                    ErrorCode::IntegrityViolation,
                    "Falha ao ler bloco armazenado no fluxo Deflate.",
                )
            })?;
            self.remaining -= needed;
        }
        Ok(())
    }
}

struct HuffmanTable {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> CoreResult<Self> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err(CoreError::new(
                    ErrorCode::IntegrityViolation,
                    "Comprimento de código Huffman inválido no arquivo ZIP.",
                ));
            }
            if len > 0 {
                counts[len as usize] += 1;
            }
        }

        let mut left = 1i32;
        for count in counts.iter().skip(1) {
            left <<= 1;
            left -= i32::from(*count);
            if left < 0 {
                return Err(CoreError::new(
                    ErrorCode::IntegrityViolation,
                    "Árvore Huffman sobrescrita no arquivo ZIP.",
                ));
            }
        }

        let mut offsets = [0u16; 16];
        let mut total = 0u16;
        for bits in 1..=15 {
            offsets[bits] = total;
            total += counts[bits];
        }

        let mut symbols = vec![0u16; total as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let pos = offsets[len as usize] as usize;
                symbols[pos] = sym as u16;
                offsets[len as usize] += 1;
            }
        }

        Ok(Self { counts, symbols })
    }

    fn decode<R: std::io::Read>(&self, reader: &mut BitReader<'_, R>) -> CoreResult<u16> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..=15 {
            code |= reader.read_bits(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(CoreError::new(
            ErrorCode::IntegrityViolation,
            "Símbolo Huffman inválido no arquivo ZIP.",
        ))
    }
}

struct InflateWriter<'a, W: std::io::Write> {
    out: &'a mut W,
    window: Vec<u8>,
    pos: usize,
    crc: u32,
    entry_written: u64,
    declared_uncompressed: u64,
    total_written: u64,
    archive_len: u64,
    max_uncompressed_bytes: u64,
    max_expansion_ratio: u64,
}

impl<'a, W: std::io::Write> InflateWriter<'a, W> {
    fn new(
        out: &'a mut W,
        declared_uncompressed: u64,
        total_written_before: u64,
        archive_len: u64,
        max_uncompressed_bytes: u64,
        max_expansion_ratio: u64,
    ) -> Self {
        Self {
            out,
            window: vec![0u8; 32 * 1024],
            pos: 0,
            crc: 0,
            entry_written: 0,
            declared_uncompressed,
            total_written: total_written_before,
            archive_len: archive_len.max(1),
            max_uncompressed_bytes,
            max_expansion_ratio,
        }
    }

    fn record_bytes(&mut self, additional: u64) -> CoreResult<()> {
        self.entry_written = self
            .entry_written
            .checked_add(additional)
            .ok_or_else(|| CoreError::new(ErrorCode::ResourceLimit, "Tamanho ZIP inválido."))?;
        if self.entry_written > self.declared_uncompressed {
            return Err(CoreError::new(
                ErrorCode::ResourceLimit,
                "Entrada ZIP excedeu o tamanho descomprimido declarado (suspeita de Zip Bomb).",
            ));
        }
        self.total_written = self
            .total_written
            .checked_add(additional)
            .ok_or_else(|| CoreError::new(ErrorCode::ResourceLimit, "Tamanho ZIP inválido."))?;
        if self.total_written > self.max_uncompressed_bytes
            || (self.total_written / self.archive_len) > self.max_expansion_ratio
        {
            return Err(CoreError::new(
                ErrorCode::ResourceLimit,
                "Extração ZIP bloqueada por exceder o limite de segurança ou taxa de expansão.",
            ));
        }
        Ok(())
    }

    fn write_slice(&mut self, data: &[u8]) -> CoreResult<()> {
        self.record_bytes(data.len() as u64)?;
        self.crc = crc32_update(self.crc, data);
        self.out.write_all(data).map_err(|_| CoreError::io())?;
        for &byte in data {
            self.window[self.pos] = byte;
            self.pos = (self.pos + 1) & 0x7FFF;
        }
        Ok(())
    }

    fn push_byte(&mut self, byte: u8) -> CoreResult<()> {
        self.record_bytes(1)?;
        self.crc = crc32_update(self.crc, &[byte]);
        self.out.write_all(&[byte]).map_err(|_| CoreError::io())?;
        self.window[self.pos] = byte;
        self.pos = (self.pos + 1) & 0x7FFF;
        Ok(())
    }

    fn copy_match(&mut self, distance: usize, length: usize) -> CoreResult<()> {
        if distance == 0 || distance > self.window.len() || (distance as u64) > self.entry_written {
            return Err(CoreError::new(
                ErrorCode::IntegrityViolation,
                "Referência retroativa inválida no fluxo Deflate.",
            ));
        }
        for _ in 0..length {
            let src_idx = (self.pos + self.window.len() - distance) & 0x7FFF;
            let byte = self.window[src_idx];
            self.push_byte(byte)?;
        }
        Ok(())
    }
}

fn fixed_deflate_tables() -> CoreResult<(HuffmanTable, HuffmanTable)> {
    let mut lit_lengths = [0u8; 288];
    lit_lengths[..=143].fill(8);
    lit_lengths[144..=255].fill(9);
    lit_lengths[256..=279].fill(7);
    lit_lengths[280..=287].fill(8);
    let dist_lengths = [5u8; 32];
    Ok((
        HuffmanTable::from_lengths(&lit_lengths)?,
        HuffmanTable::from_lengths(&dist_lengths)?,
    ))
}

fn read_dynamic_tables<R: std::io::Read>(
    reader: &mut BitReader<'_, R>,
) -> CoreResult<(HuffmanTable, HuffmanTable)> {
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 32 {
        return Err(CoreError::new(
            ErrorCode::IntegrityViolation,
            "Cabeçalho dinâmico Deflate inválido.",
        ));
    }

    let mut cl_lengths = [0u8; 19];
    for &idx in CL_ORDER.iter().take(hclen) {
        cl_lengths[idx] = reader.read_bits(3)? as u8;
    }
    let cl_table = HuffmanTable::from_lengths(&cl_lengths)?;

    let total_codes = hlit + hdist;
    let mut lengths = Vec::with_capacity(total_codes);
    while lengths.len() < total_codes {
        let sym = cl_table.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths.last().ok_or_else(|| {
                    CoreError::new(
                        ErrorCode::IntegrityViolation,
                        "Código de repetição Deflate sem valor anterior.",
                    )
                })?;
                let repeat = reader.read_bits(2)? as usize + 3;
                if lengths.len() + repeat > total_codes {
                    return Err(CoreError::new(
                        ErrorCode::IntegrityViolation,
                        "Tabela de comprimentos Deflate excede o limite.",
                    ));
                }
                lengths.resize(lengths.len() + repeat, prev);
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                if lengths.len() + repeat > total_codes {
                    return Err(CoreError::new(
                        ErrorCode::IntegrityViolation,
                        "Tabela de comprimentos Deflate excede o limite.",
                    ));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                if lengths.len() + repeat > total_codes {
                    return Err(CoreError::new(
                        ErrorCode::IntegrityViolation,
                        "Tabela de comprimentos Deflate excede o limite.",
                    ));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => {
                return Err(CoreError::new(
                    ErrorCode::IntegrityViolation,
                    "Símbolo de comprimento Deflate inválido.",
                ));
            }
        }
    }

    let lit_table = HuffmanTable::from_lengths(&lengths[..hlit])?;
    let dist_table = HuffmanTable::from_lengths(&lengths[hlit..])?;
    Ok((lit_table, dist_table))
}

fn inflate_entry<R: std::io::Read, W: std::io::Write>(
    reader: &mut R,
    compressed_size: u64,
    writer: &mut InflateWriter<'_, W>,
) -> CoreResult<()> {
    const LENGTH_BASE: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LENGTH_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [usize; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    let mut bits = BitReader::new(reader, compressed_size);
    loop {
        let bfinal = bits.read_bits(1)?;
        let btype = bits.read_bits(2)?;
        match btype {
            0 => {
                bits.align_to_byte();
                let mut hdr = [0u8; 4];
                bits.read_exact_aligned(&mut hdr)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]);
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
                if len != !nlen {
                    return Err(CoreError::new(
                        ErrorCode::IntegrityViolation,
                        "Bloco Deflate armazenado com comprimento inconsistente.",
                    ));
                }
                let mut raw = vec![0u8; usize::from(len)];
                bits.read_exact_aligned(&mut raw)?;
                writer.write_slice(&raw)?;
            }
            1 | 2 => {
                let (lit_table, dist_table) = if btype == 1 {
                    fixed_deflate_tables()?
                } else {
                    read_dynamic_tables(&mut bits)?
                };
                loop {
                    let sym = lit_table.decode(&mut bits)?;
                    match sym {
                        0..=255 => writer.push_byte(sym as u8)?,
                        256 => break,
                        257..=285 => {
                            let idx = usize::from(sym - 257);
                            let length =
                                LENGTH_BASE[idx] + bits.read_bits(LENGTH_EXTRA[idx])? as usize;
                            let dsym = dist_table.decode(&mut bits)? as usize;
                            if dsym >= DIST_BASE.len() {
                                return Err(CoreError::new(
                                    ErrorCode::IntegrityViolation,
                                    "Código de distância Deflate inválido.",
                                ));
                            }
                            let distance =
                                DIST_BASE[dsym] + bits.read_bits(DIST_EXTRA[dsym])? as usize;
                            writer.copy_match(distance, length)?;
                        }
                        _ => {
                            return Err(CoreError::new(
                                ErrorCode::IntegrityViolation,
                                "Símbolo literal/comprimento Deflate reservado.",
                            ));
                        }
                    }
                }
            }
            _ => {
                return Err(CoreError::new(
                    ErrorCode::IntegrityViolation,
                    "Tipo de bloco Deflate reservado encontrado no ZIP.",
                ));
            }
        }
        if bfinal == 1 {
            break;
        }
    }
    Ok(())
}

fn sanitize_archive_relative_path(raw_name: &str) -> CoreResult<PathBuf> {
    if has_unsafe_archive_path(raw_name) {
        return Err(CoreError::new(
            ErrorCode::PermissionDenied,
            "Arquivo ZIP rejeitado por caminho interno inseguro (path traversal).",
        ));
    }
    let mut rel = PathBuf::new();
    for segment in raw_name.split(['/', '\\']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(CoreError::new(
                ErrorCode::PermissionDenied,
                "Arquivo ZIP rejeitado por caminho interno inseguro (path traversal).",
            ));
        }
        rel.push(segment);
    }
    if rel.as_os_str().is_empty() {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Entrada ZIP possui caminho relativo vazio.",
        ));
    }
    Ok(rel)
}

fn ensure_no_symlink_components(base: &Path, relative: &Path) -> CoreResult<()> {
    let mut cursor = base.to_path_buf();
    for component in relative.components() {
        cursor.push(component);
        if let Ok(meta) = fs::symlink_metadata(&cursor)
            && meta.file_type().is_symlink()
        {
            return Err(CoreError::new(
                ErrorCode::PermissionDenied,
                "Extração ZIP bloqueada por destino contendo link simbólico.",
            ));
        }
    }
    Ok(())
}

/// Extrai um arquivo `.zip` verificado para `target_dir` com proteção anti-Zip-Bomb,
/// anti-path-traversal e rejeição de links simbólicos usando os limites padrão.
#[cfg(test)]
pub(crate) fn extract_verified_zip_archive(
    archive_path: &Path,
    target_dir: &Path,
) -> CoreResult<()> {
    extract_verified_zip_archive_with_limits(
        archive_path,
        target_dir,
        MAX_ZIP_ENTRIES,
        MAX_ZIP_UNCOMPRESSED_BYTES,
        MAX_ZIP_EXPANSION_RATIO,
    )
}

/// Extrai um arquivo `.zip` verificado para `target_dir` com limites configuráveis,
/// validação estrutural do diretório central e verificação incondicional de CRC-32.
pub(crate) fn extract_verified_zip_archive_with_limits(
    archive_path: &Path,
    target_dir: &Path,
    max_entries: usize,
    max_uncompressed_bytes: u64,
    max_expansion_ratio: u64,
) -> CoreResult<()> {
    use std::io::{Read, Seek, SeekFrom};

    let archive_meta = fs::symlink_metadata(archive_path).map_err(|_| CoreError::io())?;
    if archive_meta.file_type().is_symlink() || !archive_meta.file_type().is_file() {
        return Err(CoreError::new(
            ErrorCode::PermissionDenied,
            "Arquivo ZIP inválido ou link simbólico não permitido.",
        ));
    }
    let archive_len = archive_meta.len();
    if archive_len < 22 {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Arquivo ZIP corrompido ou truncado.",
        ));
    }

    let mut file = fs::File::open(archive_path).map_err(|_| CoreError::io())?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).map_err(|_| CoreError::io())?;
    if &magic != b"PK\x03\x04" {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "O arquivo baixado não possui assinatura ZIP válida.",
        ));
    }

    let tail_len = archive_len.min(65_557) as usize;
    let tail_start = archive_len - tail_len as u64;
    file.seek(SeekFrom::Start(tail_start))
        .map_err(|_| CoreError::io())?;
    let mut tail = vec![0u8; tail_len];
    file.read_exact(&mut tail).map_err(|_| CoreError::io())?;

    let eocd_rel = (0..=tail_len - 22)
        .rev()
        .find(|&i| &tail[i..i + 4] == b"PK\x05\x06")
        .ok_or_else(|| {
            CoreError::new(
                ErrorCode::InvalidArgument,
                "Arquivo ZIP corrompido (EOCD ausente).",
            )
        })?;
    let eocd_pos = tail_start + eocd_rel as u64;
    let eocd = &tail[eocd_rel..];

    let cd_entries = usize::from(read_u16_le_from_slice(&eocd[10..12]));
    let cd_size = u64::from(read_u32_le_from_slice(&eocd[12..16]));
    let cd_offset = u64::from(read_u32_le_from_slice(&eocd[16..20]));

    if cd_entries == 0 || cd_entries > max_entries {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            "Número de entradas internas do arquivo ZIP fora do limite permitido.",
        ));
    }
    let cd_end = cd_offset
        .checked_add(cd_size)
        .ok_or_else(|| CoreError::new(ErrorCode::InvalidArgument, "Diretório ZIP inválido."))?;
    if cd_end > eocd_pos || cd_size > 32 * 1024 * 1024 {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Diretório ZIP inconsistente ou truncado.",
        ));
    }

    file.seek(SeekFrom::Start(cd_offset))
        .map_err(|_| CoreError::io())?;
    let mut cd_bytes = vec![0u8; cd_size as usize];
    file.read_exact(&mut cd_bytes)
        .map_err(|_| CoreError::io())?;

    let mut entries = Vec::with_capacity(cd_entries);
    let mut cursor = 0usize;
    let mut declared_total_uncompressed = 0u64;

    while cursor + 46 <= cd_bytes.len() {
        if &cd_bytes[cursor..cursor + 4] != b"PK\x01\x02" {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "Entrada inválida no catálogo central do ZIP.",
            ));
        }
        let version_made_by = read_u16_le_from_slice(&cd_bytes[cursor + 4..cursor + 6]);
        let flags = read_u16_le_from_slice(&cd_bytes[cursor + 8..cursor + 10]);
        let compression_method = read_u16_le_from_slice(&cd_bytes[cursor + 10..cursor + 12]);
        let crc32 = read_u32_le_from_slice(&cd_bytes[cursor + 16..cursor + 20]);
        let compressed_size =
            u64::from(read_u32_le_from_slice(&cd_bytes[cursor + 20..cursor + 24]));
        let uncompressed_size =
            u64::from(read_u32_le_from_slice(&cd_bytes[cursor + 24..cursor + 28]));
        let name_len = usize::from(read_u16_le_from_slice(&cd_bytes[cursor + 28..cursor + 30]));
        let extra_len = usize::from(read_u16_le_from_slice(&cd_bytes[cursor + 30..cursor + 32]));
        let comment_len = usize::from(read_u16_le_from_slice(&cd_bytes[cursor + 32..cursor + 34]));
        let external_attrs = read_u32_le_from_slice(&cd_bytes[cursor + 38..cursor + 42]);
        let local_header_offset =
            u64::from(read_u32_le_from_slice(&cd_bytes[cursor + 42..cursor + 46]));

        let header_end = cursor + 46 + name_len + extra_len + comment_len;
        if header_end > cd_bytes.len() {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "Entrada ZIP truncada no diretório central.",
            ));
        }

        if (flags & 0x0001) != 0 {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "Entradas ZIP criptografadas não são suportadas.",
            ));
        }

        let unix_mode = (external_attrs >> 16) as u16;
        let host_os = version_made_by >> 8;
        if (matches!(host_os, 3 | 19) || unix_mode != 0) && (unix_mode & 0o170_000) == 0o120_000 {
            return Err(CoreError::new(
                ErrorCode::PermissionDenied,
                "Arquivo ZIP rejeitado por conter link simbólico.",
            ));
        }

        let name = String::from_utf8(cd_bytes[cursor + 46..cursor + 46 + name_len].to_vec())
            .map_err(|_| {
                CoreError::new(
                    ErrorCode::InvalidArgument,
                    "Nome de entrada ZIP em codificação inválida.",
                )
            })?;
        let is_dir = name.ends_with('/') || name.ends_with('\\');
        if !is_dir {
            let _ = sanitize_archive_relative_path(&name)?;
        } else if has_unsafe_archive_path(&name) {
            return Err(CoreError::new(
                ErrorCode::PermissionDenied,
                "Arquivo ZIP rejeitado por caminho interno inseguro (path traversal).",
            ));
        }

        declared_total_uncompressed = declared_total_uncompressed
            .checked_add(uncompressed_size)
            .ok_or_else(|| CoreError::new(ErrorCode::ResourceLimit, "Tamanho ZIP inválido."))?;
        if declared_total_uncompressed > max_uncompressed_bytes
            || (declared_total_uncompressed / archive_len.max(1)) > max_expansion_ratio
        {
            return Err(CoreError::new(
                ErrorCode::ResourceLimit,
                "Arquivo ZIP bloqueado por exceder limite ou taxa de expansão (Zip Bomb).",
            ));
        }

        entries.push(ZipEntryMeta {
            name,
            compression_method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
            unix_mode,
            is_dir,
        });
        if entries.len() > max_entries {
            return Err(CoreError::new(
                ErrorCode::ResourceLimit,
                "Quantidade de entradas no ZIP excede o limite permitido.",
            ));
        }
        cursor = header_end;
    }

    if cursor != cd_bytes.len() || entries.len() != cd_entries {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Diretório central do arquivo ZIP inconsistente ou truncado.",
        ));
    }

    if entries.is_empty() {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Arquivo ZIP não contém entradas válidas.",
        ));
    }

    fs::create_dir_all(target_dir).map_err(|_| CoreError::io())?;
    if fs::symlink_metadata(target_dir)
        .map_err(|_| CoreError::io())?
        .file_type()
        .is_symlink()
    {
        return Err(CoreError::new(
            ErrorCode::PermissionDenied,
            "Diretório de destino da extração não pode ser link simbólico.",
        ));
    }

    let mut total_actual_uncompressed = 0u64;
    for entry in entries {
        if entry.is_dir {
            let trimmed = entry.name.trim_end_matches(['/', '\\']);
            if !trimmed.is_empty() {
                let rel_dir = sanitize_archive_relative_path(trimmed)?;
                ensure_no_symlink_components(target_dir, &rel_dir)?;
                fs::create_dir_all(target_dir.join(rel_dir)).map_err(|_| CoreError::io())?;
            }
            continue;
        }

        let rel_path = sanitize_archive_relative_path(&entry.name)?;
        ensure_no_symlink_components(target_dir, &rel_path)?;
        let dest_path = target_dir.join(&rel_path);
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent).map_err(|_| CoreError::io())?;
        }

        file.seek(SeekFrom::Start(entry.local_header_offset))
            .map_err(|_| CoreError::io())?;
        let mut lfh = [0u8; 30];
        file.read_exact(&mut lfh).map_err(|_| {
            CoreError::new(
                ErrorCode::InvalidArgument,
                "Cabeçalho local de entrada ZIP inválido.",
            )
        })?;
        if &lfh[0..4] != b"PK\x03\x04" {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "Assinatura de cabeçalho local ZIP inválida.",
            ));
        }
        let lfh_name_len = u64::from(read_u16_le_from_slice(&lfh[26..28]));
        let lfh_extra_len = u64::from(read_u16_le_from_slice(&lfh[28..30]));
        let data_offset = entry
            .local_header_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(lfh_name_len))
            .and_then(|v| v.checked_add(lfh_extra_len))
            .ok_or_else(|| CoreError::new(ErrorCode::InvalidArgument, "Offset ZIP inválido."))?;
        let data_end = data_offset
            .checked_add(entry.compressed_size)
            .ok_or_else(|| CoreError::new(ErrorCode::InvalidArgument, "Tamanho ZIP inválido."))?;
        if data_end > cd_offset {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "Dados comprimidos de entrada ZIP fora dos limites do arquivo.",
            ));
        }

        file.seek(SeekFrom::Start(data_offset))
            .map_err(|_| CoreError::io())?;
        let out_file = fs::File::create(&dest_path).map_err(|_| CoreError::io())?;
        let mut buf_out = std::io::BufWriter::with_capacity(64 * 1024, out_file);
        let mut writer = InflateWriter::new(
            &mut buf_out,
            entry.uncompressed_size,
            total_actual_uncompressed,
            archive_len,
            max_uncompressed_bytes,
            max_expansion_ratio,
        );

        match entry.compression_method {
            0 => {
                if entry.compressed_size != entry.uncompressed_size {
                    return Err(CoreError::new(
                        ErrorCode::IntegrityViolation,
                        "Entrada ZIP sem compressão com tamanhos divergentes.",
                    ));
                }
                let mut remaining = entry.compressed_size;
                let mut buf = [0u8; 65_536];
                while remaining > 0 {
                    let to_read = buf.len().min(remaining as usize);
                    file.read_exact(&mut buf[..to_read]).map_err(|_| {
                        CoreError::new(
                            ErrorCode::IntegrityViolation,
                            "Falha ao ler entrada armazenada no ZIP.",
                        )
                    })?;
                    writer.write_slice(&buf[..to_read])?;
                    remaining -= to_read as u64;
                }
            }
            8 => {
                let mut buf_in = std::io::BufReader::with_capacity(64 * 1024, &mut file);
                inflate_entry(&mut buf_in, entry.compressed_size, &mut writer)?;
            }
            other => {
                return Err(CoreError::new(
                    ErrorCode::InvalidArgument,
                    format!("Método de compressão ZIP não suportado ({other})."),
                ));
            }
        }

        if writer.entry_written != entry.uncompressed_size {
            return Err(CoreError::new(
                ErrorCode::IntegrityViolation,
                "Tamanho descomprimido da entrada ZIP diverge do cabeçalho.",
            ));
        }
        if writer.crc != entry.crc32 {
            return Err(CoreError::new(
                ErrorCode::IntegrityViolation,
                "Checksum CRC-32 inválido em entrada extraída do ZIP.",
            ));
        }
        total_actual_uncompressed = writer.total_written;

        use std::io::Write;
        buf_out.flush().map_err(|_| CoreError::io())?;
        drop(buf_out);

        #[cfg(unix)]
        if (entry.unix_mode & 0o111) != 0 {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&dest_path)
                .map_err(|_| CoreError::io())?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&dest_path, perms).map_err(|_| CoreError::io())?;
        }
    }

    Ok(())
}

/// Inspeção estrutural de segurança para OOXML/ODF contra Zip Bomb e path traversal.
pub fn inspect_zip_container_safety(bytes: &[u8]) -> CoreResult<(usize, u64)> {
    if bytes.len() < 22 || !bytes.starts_with(b"PK\x03\x04") {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "O arquivo Office não possui assinatura ZIP/OOXML válida.",
        ));
    }

    // Procura EOCD nos últimos 65 KiB + 22 bytes
    let search_start = bytes.len().saturating_sub(65_557);
    let eocd_pos = (search_start..=bytes.len() - 22)
        .rev()
        .find(|&i| &bytes[i..i + 4] == b"PK\x05\x06")
        .ok_or_else(|| {
            CoreError::new(
                ErrorCode::InvalidArgument,
                "Container Office corrompido (EOCD ausente).",
            )
        })?;

    let cd_entries = read_u16_le(&bytes[eocd_pos + 10..eocd_pos + 12]).unwrap_or(0) as usize;
    let cd_size = read_u32_le(&bytes[eocd_pos + 12..eocd_pos + 16]).unwrap_or(0) as usize;
    let cd_offset = read_u32_le(&bytes[eocd_pos + 16..eocd_pos + 20]).unwrap_or(0) as usize;

    if cd_entries == 0 || cd_entries > MAX_ZIP_ENTRIES {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            "Número de entradas internas do arquivo Office fora do limite permitido.",
        ));
    }
    let cd_end = cd_offset
        .checked_add(cd_size)
        .ok_or_else(|| CoreError::new(ErrorCode::InvalidArgument, "Diretório ZIP inválido."))?;
    if cd_end > eocd_pos {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Diretório ZIP inconsistente ou truncado.",
        ));
    }

    let mut cursor = cd_offset;
    let mut parsed_entries = 0usize;
    let mut total_uncompressed = 0u64;

    while cursor + 46 <= cd_end {
        if &bytes[cursor..cursor + 4] != b"PK\x01\x02" {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "Entrada inválida no catálogo ZIP do arquivo Office.",
            ));
        }
        let uncomp_size = read_u32_le(&bytes[cursor + 24..cursor + 28]).unwrap_or(0) as u64;
        let name_len = read_u16_le(&bytes[cursor + 28..cursor + 30]).unwrap_or(0) as usize;
        let extra_len = read_u16_le(&bytes[cursor + 30..cursor + 32]).unwrap_or(0) as usize;
        let comment_len = read_u16_le(&bytes[cursor + 32..cursor + 34]).unwrap_or(0) as usize;

        let header_end = cursor + 46 + name_len + extra_len + comment_len;
        if header_end > cd_end {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "Entrada ZIP truncada.",
            ));
        }

        let name = String::from_utf8_lossy(&bytes[cursor + 46..cursor + 46 + name_len]);
        if has_unsafe_archive_path(&name) {
            return Err(CoreError::new(
                ErrorCode::PermissionDenied,
                "Arquivo Office rejeitado por caminho interno inseguro (path traversal).",
            ));
        }

        total_uncompressed = total_uncompressed
            .checked_add(uncomp_size)
            .ok_or_else(|| CoreError::new(ErrorCode::ResourceLimit, "Tamanho ZIP inválido."))?;
        if total_uncompressed > MAX_ZIP_UNCOMPRESSED_BYTES {
            return Err(CoreError::new(
                ErrorCode::ResourceLimit,
                "Tamanho descompactado do documento excede o limite de segurança (512 MB).",
            ));
        }

        parsed_entries += 1;
        if parsed_entries > MAX_ZIP_ENTRIES {
            return Err(CoreError::new(
                ErrorCode::ResourceLimit,
                "Quantidade de entradas no container excede o limite permitido.",
            ));
        }
        cursor = header_end;
    }

    let compressed_len = (bytes.len() as u64).max(1);
    if total_uncompressed / compressed_len > MAX_ZIP_EXPANSION_RATIO {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            "Taxa de expansão do documento sugere Zip Bomb e foi bloqueada.",
        ));
    }

    Ok((parsed_entries, total_uncompressed))
}

fn sanitize_extension(file_name: &str) -> CoreResult<String> {
    if file_name.is_empty()
        || file_name.len() > 220
        || file_name
            .chars()
            .any(|c| c == '/' || c == '\\' || c == '\0')
    {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Nome de arquivo inválido.",
        ));
    }
    let ext = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .ok_or_else(|| {
            CoreError::new(
                ErrorCode::InvalidArgument,
                "Arquivo sem extensão reconhecida para conversão Office.",
            )
        })?;
    Ok(ext)
}

pub fn preflight_office_input(
    kind: OfficeConversionKind,
    file_name: &str,
    bytes: &[u8],
) -> CoreResult<String> {
    if bytes.is_empty() {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "O arquivo enviado está vazio.",
        ));
    }
    if bytes.len() > MAX_OFFICE_INPUT_BYTES {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            "O arquivo ultrapassa o limite de 128 MB para conversão Office.",
        ));
    }

    let ext = sanitize_extension(file_name)?;
    let ole2_magic = [0xD0u8, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

    match (kind, ext.as_str()) {
        (OfficeConversionKind::WordToPdf, "docx" | "odt")
        | (OfficeConversionKind::ExcelToPdf, "xlsx" | "ods")
        | (OfficeConversionKind::PowerPointToPdf, "pptx" | "odp") => {
            inspect_zip_container_safety(bytes)?;
        }
        (OfficeConversionKind::WordToPdf, "doc")
        | (OfficeConversionKind::ExcelToPdf, "xls")
        | (OfficeConversionKind::PowerPointToPdf, "ppt") => {
            if !bytes.starts_with(&ole2_magic) {
                return Err(CoreError::new(
                    ErrorCode::InvalidArgument,
                    "Arquivo binário Office legado inválido.",
                ));
            }
        }
        (OfficeConversionKind::WordToPdf, "rtf") => {
            if !bytes.starts_with(b"{\\rtf") {
                return Err(CoreError::new(
                    ErrorCode::InvalidArgument,
                    "Arquivo RTF inválido.",
                ));
            }
        }
        (OfficeConversionKind::PdfToPowerPoint, "pdf") => {
            if !bytes.starts_with(b"%PDF-") {
                return Err(CoreError::new(
                    ErrorCode::InvalidArgument,
                    "O arquivo enviado não possui cabeçalho PDF válido.",
                ));
            }
        }
        _ => {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                format!("Formato '.{ext}' incompatível com a conversão selecionada."),
            ));
        }
    }

    Ok(ext)
}

/// Procura o executável `soffice` diretamente dentro de um diretório base.
#[must_use]
pub(crate) fn resolve_office_executable_in_dir(dir: &Path) -> Option<PathBuf> {
    [
        dir.join("program").join("soffice.exe"),
        dir.join("program").join("soffice"),
        dir.join("soffice.exe"),
        dir.join("soffice"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// Resolve o executável `soffice` instalado no Superpoder Office.
#[must_use]
pub fn resolve_office_executable(root: &Path) -> Option<PathBuf> {
    let explicit_dir = env::var_os("NEXOHUB_OFFICE_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| OFFICE_DIR_OVERRIDE.get().cloned());
    let base = explicit_dir.clone().unwrap_or_else(|| root.join("office"));

    if let Some(found) = resolve_office_executable_in_dir(&base) {
        return Some(found);
    }

    if explicit_dir.is_none() {
        let mut candidates = Vec::new();
        for env_key in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(dir) = env::var_os(env_key).map(PathBuf::from) {
                candidates.push(dir.join("LibreOffice").join("program").join("soffice.exe"));
                candidates.push(
                    dir.join("Programs")
                        .join("LibreOffice")
                        .join("program")
                        .join("soffice.exe"),
                );
            }
        }
        if let Some(path_var) = env::var_os("PATH") {
            for dir in env::split_paths(&path_var) {
                candidates.push(dir.join("soffice.exe"));
                candidates.push(dir.join("soffice"));
            }
        }
        return candidates.into_iter().find(|path| path.is_file());
    }

    None
}

fn user_installation_file_url(dir: &Path) -> String {
    let normalized = dunce::canonicalize(dir)
        .unwrap_or_else(|_| dir.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len());
    for byte in normalized.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(*byte as char);
            }
            _ => {
                use std::fmt::Write;
                let _ = write!(encoded, "%{byte:02X}");
            }
        }
    }
    let prefix = if encoded.starts_with('/') {
        "file://"
    } else {
        "file:///"
    };
    format!("{prefix}{encoded}")
}

fn to_file_url_arg(dir: &Path) -> String {
    format!("-env:UserInstallation={}", user_installation_file_url(dir))
}

fn read_bounded_stderr<R: std::io::Read>(mut reader: R, max_kept_bytes: usize) -> String {
    let mut kept = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if kept.len() < max_kept_bytes {
                    let take = (max_kept_bytes - kept.len()).min(n);
                    kept.extend_from_slice(&chunk[..take]);
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&kept).trim().to_string()
}

fn build_soffice_args(
    target_ext: &str,
    profile_dir: &Path,
    input_file_name: &str,
    extra_args: &[&str],
) -> Vec<String> {
    let mut args = vec![
        to_file_url_arg(profile_dir),
        "--headless".to_string(),
        "--norestore".to_string(),
        "--invisible".to_string(),
        "--nodefault".to_string(),
        "--nolockcheck".to_string(),
        "--nologo".to_string(),
    ];
    args.extend(extra_args.iter().map(|s| (*s).to_string()));
    args.push("--convert-to".to_string());
    args.push(target_ext.to_string());
    args.push("--outdir".to_string());
    args.push("out".to_string());
    args.push(input_file_name.to_string());
    args
}

pub fn convert_office_bytes(request: &ConvertOfficeRequest) -> CoreResult<ConvertOfficeResult> {
    let ext = preflight_office_input(request.kind, &request.file_name, &request.bytes)?;
    let root = runtime_root();
    let soffice = resolve_office_executable(&root).ok_or_else(|| {
        CoreError::new(
            ErrorCode::CapabilityNotFound,
            "O Superpoder Office (LibreOffice local) ainda não está instalado neste computador.",
        )
    })?;

    let work = crate::sidecar::SensitiveTempDir::create().map_err(|_| CoreError::io())?;
    let profile_dir = work.path("profile");
    let out_dir = work.path("out");
    fs::create_dir_all(&profile_dir).map_err(|_| CoreError::io())?;
    fs::create_dir_all(&out_dir).map_err(|_| CoreError::io())?;

    let input_file_name = format!("input.{ext}");
    work.write_private(&input_file_name, &request.bytes)
        .map_err(|_| CoreError::io())?;

    let (target_ext, target_mime, extra_args): (&str, &str, &[&str]) = match request.kind {
        OfficeConversionKind::WordToPdf
        | OfficeConversionKind::ExcelToPdf
        | OfficeConversionKind::PowerPointToPdf => ("pdf", "application/pdf", &[]),
        OfficeConversionKind::PdfToPowerPoint => (
            "pptx",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            &["--infilter=impress_pdf_import"],
        ),
    };

    let started = Instant::now();
    let executable = if cfg!(windows)
        && soffice
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        let com_candidate = soffice.with_extension("com");
        if com_candidate.is_file() {
            com_candidate
        } else {
            soffice.clone()
        }
    } else {
        soffice.clone()
    };

    let deadline = Duration::from_secs(SOFFICE_TIMEOUT_SECS);
    let mut last_stderr = String::new();
    let mut succeeded = false;

    let soffice_args = build_soffice_args(target_ext, &profile_dir, &input_file_name, extra_args);

    for attempt in 0..2 {
        let mut cmd = Command::new(&executable);
        cmd.current_dir(work.root())
            .args(&soffice_args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(not(windows))]
        cmd.env("HOME", work.root());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|_| {
            CoreError::new(
                ErrorCode::CapabilityNotFound,
                "Não foi possível iniciar o motor local LibreOffice.",
            )
        })?;

        let stderr_handle = child
            .stderr
            .take()
            .map(|stderr| std::thread::spawn(move || read_bounded_stderr(stderr, 8192)));

        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => {
                    if started.elapsed() > deadline {
                        #[cfg(target_os = "windows")]
                        let _ = Command::new("taskkill")
                            .args(["/F", "/T", "/PID", &child.id().to_string()])
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                        let _ = child.kill();
                        let _ = child.wait();
                        if let Some(handle) = stderr_handle {
                            let _ = handle.join();
                        }
                        return Err(CoreError::new(
                            ErrorCode::SidecarTimeout,
                            "A conversão Office excedeu o tempo máximo de 120 segundos.",
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(40));
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(handle) = stderr_handle {
                        let _ = handle.join();
                    }
                    return Err(CoreError::io());
                }
            }
        };

        if let Some(handle) = stderr_handle
            && let Ok(text) = handle.join()
        {
            last_stderr = text;
        }

        if status.success() {
            succeeded = true;
            break;
        }
        // Exit code 81 no LibreOffice indica reinicialização após criar UserInstallation
        if attempt == 0 && status.code() == Some(81) {
            continue;
        }
        break;
    }

    if !succeeded {
        let detail = if last_stderr.is_empty() {
            "O motor local não conseguiu converter este documento Office.".to_string()
        } else {
            format!("O motor local não conseguiu converter este documento Office ({last_stderr}).")
        };
        return Err(CoreError::new(ErrorCode::PdfProcessing, detail));
    }

    let produced_path = out_dir.join(format!("input.{target_ext}"));
    let meta = fs::symlink_metadata(&produced_path).map_err(|_| {
        CoreError::new(
            ErrorCode::PdfProcessing,
            "O documento convertido não foi gerado pelo motor Office.",
        )
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(CoreError::new(
            ErrorCode::PdfProcessing,
            "O arquivo gerado pelo motor Office é inválido.",
        ));
    }
    if meta.len() == 0 || meta.len() > MAX_OFFICE_OUTPUT_BYTES {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            "O documento convertido excedeu o limite máximo permitido pelo motor Office.",
        ));
    }
    let out_bytes = fs::read(&produced_path).map_err(|_| {
        CoreError::new(
            ErrorCode::PdfProcessing,
            "O documento convertido não foi gerado pelo motor Office.",
        )
    })?;

    if target_ext == "pdf"
        && (!out_bytes.starts_with(b"%PDF-") || lopdf::Document::load_mem(&out_bytes).is_err())
    {
        return Err(CoreError::new(
            ErrorCode::PdfProcessing,
            "O PDF gerado pela conversão Office falhou na validação estrutural.",
        ));
    }
    if target_ext == "pptx" && !out_bytes.starts_with(b"PK\x03\x04") {
        return Err(CoreError::new(
            ErrorCode::PdfProcessing,
            "A apresentação PPTX gerada falhou na validação estrutural.",
        ));
    }

    let stem = request
        .file_name
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&request.file_name);
    let output_len = out_bytes.len();
    Ok(ConvertOfficeResult {
        file_name: format!("{stem}.{target_ext}"),
        mime_type: target_mime.to_string(),
        bytes: out_bytes,
        output_bytes_len: output_len,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    fn build_synthetic_zip(entry_name: &str, uncompressed: &[u8]) -> Vec<u8> {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(uncompressed).unwrap();
        let compressed = encoder.finish().unwrap();
        let crc = crc32_update(0, uncompressed);

        let mut buf = Vec::new();
        // Local file header
        buf.extend_from_slice(b"PK\x03\x04");
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&8u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(uncompressed.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(entry_name.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(entry_name.as_bytes());
        buf.extend_from_slice(&compressed);

        let cd_offset = buf.len() as u32;
        // Central directory header
        buf.extend_from_slice(b"PK\x01\x02");
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&20u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&8u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(uncompressed.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(entry_name.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(entry_name.as_bytes());

        let cd_size = (buf.len() as u32) - cd_offset;
        // EOCD
        buf.extend_from_slice(b"PK\x05\x06");
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&cd_size.to_le_bytes());
        buf.extend_from_slice(&cd_offset.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf
    }

    #[test]
    fn accepts_clean_docx_and_rejects_zip_bomb_or_traversal() {
        let valid_docx = build_synthetic_zip("word/document.xml", b"<w:document/>");
        assert!(
            preflight_office_input(
                OfficeConversionKind::WordToPdf,
                "contrato.docx",
                &valid_docx
            )
            .is_ok()
        );

        let traversal = build_synthetic_zip("../../Windows/System32/evil.dll", b"boom");
        let err = preflight_office_input(OfficeConversionKind::WordToPdf, "evil.docx", &traversal)
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::PermissionDenied);

        let giant_payload = vec![b'A'; 400_000];
        let zip_bomb = build_synthetic_zip("word/media/huge.xml", &giant_payload);
        let bomb_err =
            preflight_office_input(OfficeConversionKind::WordToPdf, "bomb.docx", &zip_bomb)
                .unwrap_err();
        assert_eq!(bomb_err.code, ErrorCode::ResourceLimit);
    }

    #[test]
    fn refuses_mismatched_extension_or_missing_runtime() {
        let zip_bytes = build_synthetic_zip("word/document.xml", b"<w:document/>");
        let mismatch =
            preflight_office_input(OfficeConversionKind::ExcelToPdf, "errado.docx", &zip_bytes)
                .unwrap_err();
        assert_eq!(mismatch.code, ErrorCode::InvalidArgument);

        let res = convert_office_bytes(&ConvertOfficeRequest {
            project_path: None,
            kind: OfficeConversionKind::WordToPdf,
            file_name: "relatorio.docx".to_string(),
            bytes: zip_bytes,
        });
        if resolve_office_executable(&runtime_root()).is_none() {
            assert_eq!(res.unwrap_err().code, ErrorCode::CapabilityNotFound);
        }
    }

    #[test]
    fn build_soffice_args_uses_relative_paths_and_encodes_profile_spaces() {
        let spaced_profile = Path::new(r"C:\Users\Boni Jr\AppData\Local\Temp\profile");
        let args = build_soffice_args("pdf", spaced_profile, "input.docx", &[]);
        assert!(args[0].starts_with("-env:UserInstallation=file:///"));
        assert!(args[0].contains("Boni%20Jr"));
        assert!(!args[0].contains(' '));
        assert_eq!(args[args.len() - 3], "--outdir");
        assert_eq!(args[args.len() - 2], "out");
        assert_eq!(args[args.len() - 1], "input.docx");
    }

    #[test]
    fn extract_verified_zip_archive_extracts_valid_and_rejects_traversal_symlink_and_bomb() {
        let base = env::temp_dir().join(format!("nexohub-zip-extract-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).expect("create base");

        // 1. Extração válida com subdiretório
        let valid_zip_path = base.join("valid.zip");
        let valid_out = base.join("valid_out");
        let valid_payload = b"MZ-libreoffice-binary-content-repeated-for-deflate-test-0123456789";
        let valid_zip = build_synthetic_zip("program/soffice.exe", valid_payload);
        fs::write(&valid_zip_path, &valid_zip).expect("write valid zip");
        extract_verified_zip_archive(&valid_zip_path, &valid_out)
            .expect("extração válida deve suceder");
        assert_eq!(
            fs::read(valid_out.join("program").join("soffice.exe")).expect("read extracted"),
            valid_payload
        );

        // 2. Rejeição de path traversal
        let traversal_zip_path = base.join("traversal.zip");
        let traversal_out = base.join("traversal_out");
        let traversal_zip = build_synthetic_zip("../../evil.dll", b"boom");
        fs::write(&traversal_zip_path, &traversal_zip).expect("write traversal zip");
        let trav_err =
            extract_verified_zip_archive(&traversal_zip_path, &traversal_out).unwrap_err();
        assert_eq!(trav_err.code, ErrorCode::PermissionDenied);

        // 3. Rejeição de Unix mode symlink (0o120777 << 16)
        let mut symlink_zip = build_synthetic_zip("program/soffice", b"/etc/passwd");
        let cd_pos = symlink_zip
            .windows(4)
            .rposition(|w| w == b"PK\x01\x02")
            .expect("cd header");
        symlink_zip[cd_pos + 4..cd_pos + 6].copy_from_slice(&((3u16 << 8) | 20).to_le_bytes());
        symlink_zip[cd_pos + 38..cd_pos + 42].copy_from_slice(&(0o120_777u32 << 16).to_le_bytes());
        let symlink_zip_path = base.join("symlink.zip");
        let symlink_out = base.join("symlink_out");
        fs::write(&symlink_zip_path, &symlink_zip).expect("write symlink zip");
        let sym_err = extract_verified_zip_archive(&symlink_zip_path, &symlink_out).unwrap_err();
        assert_eq!(sym_err.code, ErrorCode::PermissionDenied);

        // 4. Rejeição de Zip Bomb
        let bomb_zip_path = base.join("bomb.zip");
        let bomb_out = base.join("bomb_out");
        let bomb_zip = build_synthetic_zip("huge.bin", &vec![b'A'; 400_000]);
        fs::write(&bomb_zip_path, &bomb_zip).expect("write bomb zip");
        let bomb_err = extract_verified_zip_archive(&bomb_zip_path, &bomb_out).unwrap_err();
        assert_eq!(bomb_err.code, ErrorCode::ResourceLimit);

        // 5. Rejeição incondicional de CRC-32 zero/divergente
        let mut bad_crc_zip = build_synthetic_zip("program/soffice.exe", b"non-empty-payload");
        let cd_pos_crc = bad_crc_zip
            .windows(4)
            .rposition(|w| w == b"PK\x01\x02")
            .expect("cd header");
        bad_crc_zip[cd_pos_crc + 16..cd_pos_crc + 20].copy_from_slice(&0u32.to_le_bytes());
        let bad_crc_path = base.join("bad_crc.zip");
        let bad_crc_out = base.join("bad_crc_out");
        fs::write(&bad_crc_path, &bad_crc_zip).expect("write bad crc zip");
        let crc_err = extract_verified_zip_archive(&bad_crc_path, &bad_crc_out).unwrap_err();
        assert_eq!(crc_err.code, ErrorCode::IntegrityViolation);

        // 6. Rejeição de divergência cd_entries / cursor != cd_bytes.len()
        let mut mismatch_entries_zip = build_synthetic_zip("program/soffice.exe", b"payload");
        let eocd_pos = mismatch_entries_zip
            .windows(4)
            .rposition(|w| w == b"PK\x05\x06")
            .expect("eocd");
        mismatch_entries_zip[eocd_pos + 10..eocd_pos + 12].copy_from_slice(&2u16.to_le_bytes());
        let mismatch_entries_path = base.join("mismatch_entries.zip");
        let mismatch_entries_out = base.join("mismatch_entries_out");
        fs::write(&mismatch_entries_path, &mismatch_entries_zip).expect("write mismatch zip");
        let mismatch_err =
            extract_verified_zip_archive(&mismatch_entries_path, &mismatch_entries_out)
                .unwrap_err();
        assert_eq!(mismatch_err.code, ErrorCode::InvalidArgument);

        let mut trailing_cd_zip = build_synthetic_zip("program/soffice.exe", b"payload");
        let eocd_pos_trail = trailing_cd_zip
            .windows(4)
            .rposition(|w| w == b"PK\x05\x06")
            .expect("eocd");
        let orig_cd_size = u32::from_le_bytes(
            trailing_cd_zip[eocd_pos_trail + 12..eocd_pos_trail + 16]
                .try_into()
                .expect("cd_size"),
        );
        trailing_cd_zip.insert(eocd_pos_trail, 0x00);
        let new_eocd_pos = eocd_pos_trail + 1;
        trailing_cd_zip[new_eocd_pos + 12..new_eocd_pos + 16]
            .copy_from_slice(&(orig_cd_size + 1).to_le_bytes());
        let trailing_cd_path = base.join("trailing_cd.zip");
        let trailing_cd_out = base.join("trailing_cd_out");
        fs::write(&trailing_cd_path, &trailing_cd_zip).expect("write trailing cd zip");
        let trailing_err =
            extract_verified_zip_archive(&trailing_cd_path, &trailing_cd_out).unwrap_err();
        assert_eq!(trailing_err.code, ErrorCode::InvalidArgument);

        // 7. Parametrização extract_verified_zip_archive_with_limits
        let limited_out = base.join("limited_out");
        let limit_err =
            extract_verified_zip_archive_with_limits(&valid_zip_path, &limited_out, 10, 16, 100)
                .unwrap_err();
        assert_eq!(limit_err.code, ErrorCode::ResourceLimit);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn drains_large_stderr_without_blocking() {
        use std::io::Read;
        use std::sync::mpsc;

        struct ChannelReader {
            rx: mpsc::Receiver<Vec<u8>>,
            current: Vec<u8>,
            pos: usize,
        }

        impl Read for ChannelReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                while self.pos >= self.current.len() {
                    match self.rx.recv() {
                        Ok(chunk) => {
                            self.current = chunk;
                            self.pos = 0;
                        }
                        Err(_) => return Ok(0),
                    }
                }
                let available = &self.current[self.pos..];
                let n = available.len().min(buf.len());
                buf[..n].copy_from_slice(&available[..n]);
                self.pos += n;
                Ok(n)
            }
        }

        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(1);
        let producer = std::thread::spawn(move || {
            for _ in 0..32 {
                tx.send(vec![b'X'; 4096])
                    .expect("reader deve drenar sem travar");
            }
        });

        let captured = read_bounded_stderr(
            ChannelReader {
                rx,
                current: Vec::new(),
                pos: 0,
            },
            8192,
        );
        producer
            .join()
            .expect("produtor não deve travar após 64 KiB");
        assert_eq!(captured.len(), 8192);

        let dir_path = {
            let work = crate::sidecar::SensitiveTempDir::create().expect("temp dir");
            let root = work.root().to_path_buf();
            assert!(root.is_dir());
            root
        };
        assert!(!dir_path.exists());

        let url = user_installation_file_url(Path::new(r"C:\Users\Boni Jr\profile"));
        assert!(url.starts_with("file:///"));
        assert!(url.contains("Boni%20Jr"));
        assert!(!url.contains(' '));
    }
}
