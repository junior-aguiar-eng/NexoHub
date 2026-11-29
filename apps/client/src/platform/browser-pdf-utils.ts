import { translate } from "@/i18n";

// Cria um pacote ZIP real em memória (formato PKZip sem compressão - Store)
export function createZipArchive(files: Array<{ name: string; data: Uint8Array }>): Uint8Array {
  const localHeaders: Uint8Array[] = [];
  const centralDirs: Uint8Array[] = [];
  let offset = 0;

  for (const file of files) {
    const nameBytes = new TextEncoder().encode(file.name);
    const fileData = file.data;
    const crc = computeCrc32(fileData);
    const size = fileData.length;

    // Cabeçalho local do arquivo (30 bytes + tamanho do nome)
    const localHeader = new Uint8Array(30 + nameBytes.length);
    const lView = new DataView(localHeader.buffer);
    lView.setUint32(0, 0x04034b50, true); // Assinatura PK\x03\x04
    lView.setUint16(4, 10, true); // Versão mínima (1.0)
    lView.setUint16(6, 0x0800, true); // Nome codificado em UTF-8 (bit 11)
    lView.setUint16(8, 0, true); // Método de compressão (0 = Store)
    lView.setUint16(10, 0, true); // Hora modificação
    lView.setUint16(12, 0, true); // Data modificação
    lView.setUint32(14, crc, true); // CRC32
    lView.setUint32(18, size, true); // Tamanho comprimido
    lView.setUint32(22, size, true); // Tamanho não comprimido
    lView.setUint16(26, nameBytes.length, true); // Tamanho do nome do arquivo
    lView.setUint16(28, 0, true); // Tamanho do campo extra
    localHeader.set(nameBytes, 30);

    localHeaders.push(localHeader, fileData);

    // Registro no diretório central (46 bytes + tamanho do nome)
    const centralDir = new Uint8Array(46 + nameBytes.length);
    const cView = new DataView(centralDir.buffer);
    cView.setUint32(0, 0x02014b50, true); // Assinatura PK\x01\x02
    cView.setUint16(4, 20, true); // Versão feita por
    cView.setUint16(6, 10, true); // Versão necessária
    cView.setUint16(8, 0x0800, true); // Nome codificado em UTF-8 (bit 11)
    cView.setUint16(10, 0, true); // Método de compressão (0 = Store)
    cView.setUint16(12, 0, true); // Hora
    cView.setUint16(14, 0, true); // Data
    cView.setUint32(16, crc, true); // CRC32
    cView.setUint32(20, size, true); // Tamanho comprimido
    cView.setUint32(24, size, true); // Tamanho não comprimido
    cView.setUint16(28, nameBytes.length, true); // Tamanho do nome
    cView.setUint16(30, 0, true); // Campo extra
    cView.setUint16(32, 0, true); // Comentário do arquivo
    cView.setUint16(34, 0, true); // Número do disco inicial
    cView.setUint16(36, 0, true); // Atributos internos
    cView.setUint32(38, 0, true); // Atributos externos
    cView.setUint32(42, offset, true); // Offset do cabeçalho local
    centralDir.set(nameBytes, 46);

    centralDirs.push(centralDir);
    offset += localHeader.length + fileData.length;
  }

  const centralDirOffset = offset;
  let centralDirSize = 0;
  for (const cd of centralDirs) {
    centralDirSize += cd.length;
  }

  // Fim do diretório central (22 bytes)
  const endRecord = new Uint8Array(22);
  const eView = new DataView(endRecord.buffer);
  eView.setUint32(0, 0x06054b50, true); // Assinatura PK\x05\x06
  eView.setUint16(4, 0, true); // Número do disco
  eView.setUint16(6, 0, true); // Disco onde começa o dir central
  eView.setUint16(8, files.length, true); // Entradas no disco
  eView.setUint16(10, files.length, true); // Total de entradas
  eView.setUint32(12, centralDirSize, true); // Tamanho do diretório central
  eView.setUint32(16, centralDirOffset, true); // Offset de início do dir central
  eView.setUint16(20, 0, true); // Comentário do ZIP

  // Concatena todos os blocos em um único buffer
  const totalLength = offset + centralDirSize + endRecord.length;
  const out = new Uint8Array(totalLength);
  let pos = 0;

  for (const part of [...localHeaders, ...centralDirs, endRecord]) {
    out.set(part, pos);
    pos += part.length;
  }

  return out;
}

// Tabela e cálculo rápido de CRC32 padrão IEEE
const CRC_TABLE = new Uint32Array(256);
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) {
    c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  CRC_TABLE[n] = c >>> 0;
}

function computeCrc32(data: Uint8Array): number {
  let crc = 0 ^ -1;
  for (let i = 0; i < data.length; i++) {
    crc = (crc >>> 8) ^ CRC_TABLE[(crc ^ data[i]) & 0xff];
  }
  return (crc ^ -1) >>> 0;
}

/** Marcador neutro quando a renderização da página não está disponível. */
export function createSvgPageThumbnail(
  pageNumber: number,
  _rotation: number = 0,
  totalPages: number = 1,
): string {
  const svg = `
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 220" width="160" height="220">
  <rect x="10" y="10" width="140" height="200" rx="6" fill="#f8fafc" stroke="#cbd5e1" stroke-width="1.5" />
  <text x="80" y="104" font-family="system-ui, sans-serif" font-size="11" fill="#64748b" text-anchor="middle">${translate("common.previewUnavailable")}</text>
  <text x="80" y="124" font-family="system-ui, sans-serif" font-size="11" fill="#64748b" text-anchor="middle">${translate("common.pageShortOfTotal").replace("{page}", String(pageNumber)).replace("{total}", String(totalPages))}</text>
</svg>`.trim();
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}
