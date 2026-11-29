//! Gerenciamento do ciclo de vida, status e instalação de superpoderes documentais locais.

use crate::error::{CoreError, CoreResult, ErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

static RUNTIME_ROOT_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();
static MODELS_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();
static ACTIVE_CAPABILITY_DOWNLOADS: LazyLock<Mutex<HashMap<String, Arc<AtomicBool>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

struct ActiveDownloadGuard {
    capability_id: String,
    flag: Arc<AtomicBool>,
}

impl ActiveDownloadGuard {
    fn register(capability_id: &str) -> CoreResult<(Self, Arc<AtomicBool>)> {
        let flag = Arc::new(AtomicBool::new(false));
        let mut map = ACTIVE_CAPABILITY_DOWNLOADS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if map.contains_key(capability_id) {
            return Err(CoreError::new(
                ErrorCode::CapabilityInstallationFailed,
                format!("Já existe um download em andamento para '{capability_id}'."),
            ));
        }
        map.insert(capability_id.to_string(), Arc::clone(&flag));
        Ok((
            Self {
                capability_id: capability_id.to_string(),
                flag: Arc::clone(&flag),
            },
            flag,
        ))
    }
}

impl Drop for ActiveDownloadGuard {
    fn drop(&mut self) {
        let mut map = ACTIVE_CAPABILITY_DOWNLOADS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if map
            .get(&self.capability_id)
            .is_some_and(|current| Arc::ptr_eq(current, &self.flag))
        {
            map.remove(&self.capability_id);
        }
    }
}

pub fn configure_runtime_root(path: PathBuf) {
    let _ = RUNTIME_ROOT_OVERRIDE.set(path);
}

pub fn configure_models_dir(path: PathBuf) {
    let _ = MODELS_DIR_OVERRIDE.set(path);
}

pub(crate) fn configured_runtime_root() -> Option<PathBuf> {
    env::var_os("NEXOHUB_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| RUNTIME_ROOT_OVERRIDE.get().cloned())
}

pub(crate) fn configured_models_dir() -> Option<PathBuf> {
    env::var_os("NEXOHUB_TRANSLATION_MODELS_DIR")
        .filter(|v| !v.is_empty())
        .or_else(|| env::var_os("NEXOHUB_MODELS_DIR").filter(|v| !v.is_empty()))
        .map(PathBuf::from)
        .or_else(|| MODELS_DIR_OVERRIDE.get().cloned())
        .or_else(|| {
            RUNTIME_ROOT_OVERRIDE
                .get()
                .map(|root| root.join("models"))
                .filter(|p| p.is_dir())
        })
}

pub(crate) fn resolve_models_dir(root: &Path) -> PathBuf {
    resolve_models_dir_with_override(root, MODELS_DIR_OVERRIDE.get().map(PathBuf::as_path))
}

fn resolve_models_dir_with_override(root: &Path, override_dir: Option<&Path>) -> PathBuf {
    env::var_os("NEXOHUB_TRANSLATION_MODELS_DIR")
        .filter(|v| !v.is_empty())
        .or_else(|| env::var_os("NEXOHUB_MODELS_DIR").filter(|v| !v.is_empty()))
        .map(PathBuf::from)
        .or_else(|| override_dir.map(Path::to_path_buf))
        .unwrap_or_else(|| root.join("models"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityCategory {
    Translation,
    Vision,
    Review,
    Compression,
    Office,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityStatus {
    NotInstalled,
    Downloading,
    Installed,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityItem {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub benefit: String,
    pub category: CapabilityCategory,
    pub disk_size_bytes: u64,
    pub status: CapabilityStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_percent: Option<u8>,
    pub is_optional: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ListCapabilitiesRequest {
    pub category: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListCapabilitiesResult {
    pub capabilities: Vec<CapabilityItem>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallCapabilityRequest {
    pub capability_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallCapabilityResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelCapabilityDownloadRequest {
    pub capability_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelCapabilityDownloadResult {
    pub success: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallCapabilityRequest {
    pub capability_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallCapabilityResult {
    pub success: bool,
    pub freed_bytes: u64,
}

pub(crate) fn runtime_root() -> PathBuf {
    if let Some(dir) = configured_runtime_root() {
        return dir;
    }
    // Procura por ./runtime no diretório atual ou ancestrais
    if let Ok(current) = env::current_dir() {
        for ancestor in current.ancestors().take(5) {
            let candidate = ancestor.join("runtime");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    PathBuf::from("runtime")
}

fn is_translation_installed(root: &Path) -> bool {
    is_translation_installed_with_override(root, MODELS_DIR_OVERRIDE.get().map(PathBuf::as_path))
}

fn is_translation_installed_with_override(root: &Path, override_dir: Option<&Path>) -> bool {
    let dir = resolve_models_dir_with_override(root, override_dir);
    let opus_dir = dir.join("opus-mt-tc-big-en-pt");
    opus_dir.join("model.bin").exists() && opus_dir.join("source.spm").exists()
}

fn has_lt_jar(dir: &Path) -> bool {
    dir.join("languagetool-commandline.jar").is_file()
        || dir
            .join("languagetool")
            .join("languagetool-commandline.jar")
            .is_file()
        || dir.join("languagetool-server.jar").is_file()
        || dir
            .join("languagetool")
            .join("languagetool-server.jar")
            .is_file()
}

fn is_review_installed(root: &Path) -> bool {
    let dir = env::var_os("NEXOHUB_LANGUAGETOOL_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(crate::language_tool::configured_installation_root)
        .unwrap_or_else(|| root.join("languagetool"));
    has_lt_jar(&dir)
}

fn has_python_dir_artifacts(dir: &Path) -> bool {
    const PY_EXECUTABLES: [&str; 7] = [
        "python.exe",
        "Scripts/python.exe",
        "bin/python",
        "bin/python3",
        "python",
        ".venv/Scripts/python.exe",
        ".venv/bin/python",
    ];
    let has_exe = PY_EXECUTABLES.iter().any(|rel| dir.join(rel).is_file());
    let has_module = dir.join("nexohub_document_engine").is_dir()
        || dir.join("src").join("nexohub_document_engine").is_dir();
    has_exe || has_module
}

fn is_ocr_installed(root: &Path) -> bool {
    if let Some(dir) = env::var_os("NEXOHUB_PYTHON_DIR").filter(|v| !v.is_empty()) {
        return has_python_dir_artifacts(&PathBuf::from(dir));
    }
    let sidecar_venv = root.parent().unwrap_or(root).join("engines/python/.venv");
    sidecar_venv.exists() || crate::python_engine::is_sidecar_available()
}

fn is_compress_installed(root: &Path) -> bool {
    let dir = root.join("compression");
    dir.exists()
}

fn is_office_installed(root: &Path) -> bool {
    crate::office_engine::resolve_office_executable(root).is_some()
}

/// Lista todas as capacidades com suas informações amigáveis e status em tempo real.
pub fn list_capabilities(_request: ListCapabilitiesRequest) -> CoreResult<ListCapabilitiesResult> {
    let root = runtime_root();

    let translation_status = if is_translation_installed(&root) {
        CapabilityStatus::Installed
    } else {
        CapabilityStatus::NotInstalled
    };

    let review_status = if is_review_installed(&root) {
        CapabilityStatus::Installed
    } else {
        CapabilityStatus::NotInstalled
    };

    let ocr_status = if is_ocr_installed(&root) {
        CapabilityStatus::Installed
    } else {
        CapabilityStatus::NotInstalled
    };

    let compress_status = if is_compress_installed(&root) {
        CapabilityStatus::Installed
    } else {
        CapabilityStatus::NotInstalled
    };

    let office_status = if is_office_installed(&root) {
        CapabilityStatus::Installed
    } else {
        CapabilityStatus::NotInstalled
    };

    let capabilities = vec![
        CapabilityItem {
            id: "translation.neural".to_string(),
            title: "Tradutor de Documentos com Inteligência Privada".to_string(),
            summary: "Tradução de textos e documentos em inglês para português com fluência profissional humana.".to_string(),
            benefit: "Permite traduzir contratos e relatórios com sigilo absoluto, sem que nenhum dado saia do seu computador.".to_string(),
            category: CapabilityCategory::Translation,
            disk_size_bytes: 367_001_600, // ~350 MB
            status: translation_status,
            progress_percent: None,
            is_optional: true,
        },
        CapabilityItem {
            id: "ocr.vision".to_string(),
            title: "Leitor de Documentos Digitalizados (OCR)".to_string(),
            summary: "Reconhecimento óptico de caracteres em imagens e PDFs escaneados.".to_string(),
            benefit: "Extrai texto de recibos, fotos de folhas e contratos digitalizados sem precisar redigitar nada.".to_string(),
            category: CapabilityCategory::Vision,
            disk_size_bytes: 157_286_400, // ~150 MB
            status: ocr_status,
            progress_percent: None,
            is_optional: true,
        },
        CapabilityItem {
            id: "text.deep_review".to_string(),
            title: "Revisor Gramatical Profundo".to_string(),
            summary: "Análise sintática avançada com mais de 2.000 regras formais da língua culta.".to_string(),
            benefit: "Caça erros sutis de concordância, regência e pontuação formal para garantir textos impecáveis.".to_string(),
            category: CapabilityCategory::Review,
            disk_size_bytes: 188_743_680, // ~180 MB
            status: review_status,
            progress_percent: None,
            is_optional: true,
        },
        CapabilityItem {
            id: "pdf.super_compress".to_string(),
            title: "Super-Compactador de PDFs".to_string(),
            summary: "Compactação profunda com reamostragem inteligente de imagens para e-mails e tribunais.".to_string(),
            benefit: "Reduz arquivos pesados para atender aos limites rígidos de envio de portais e peticionamentos.".to_string(),
            category: CapabilityCategory::Compression,
            disk_size_bytes: 41_943_040, // ~40 MB
            status: compress_status,
            progress_percent: None,
            is_optional: true,
        },
        CapabilityItem {
            id: "office.suite".to_string(),
            title: "Conversor Profissional Office (Word, Excel, PowerPoint)".to_string(),
            summary: "Converte documentos Word, planilhas Excel e apresentações PowerPoint mantendo diagramação e fontes locais.".to_string(),
            benefit: "Garante conversão de alta fidelidade no seu computador, sem enviar arquivos sigilosos pela internet.".to_string(),
            category: CapabilityCategory::Office,
            disk_size_bytes: 293_601_280, // ~280 MB
            status: office_status,
            progress_percent: None,
            is_optional: true,
        },
    ];

    Ok(ListCapabilitiesResult { capabilities })
}

fn cancelled_download_error(dest: &Path) -> CoreError {
    CoreError::new(
        ErrorCode::CapabilityInstallationFailed,
        format!("Download de {} cancelado pelo usuário.", dest.display()),
    )
}

/// Baixa um arquivo via HTTP em streaming, calculando o hash SHA-256 em voo.
pub fn download_file_with_sha256(
    url: &str,
    dest: &Path,
    expected_sha256: Option<&str>,
    max_bytes: u64,
    cancel_flag: &AtomicBool,
) -> CoreResult<()> {
    if cancel_flag.load(Ordering::Acquire) {
        return Err(cancelled_download_error(dest));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|_| CoreError::io())?;
    }

    let response = ureq::get(url)
        .timeout(std::time::Duration::from_secs(300))
        .call()
        .map_err(|e| {
            CoreError::new(
                ErrorCode::CapabilityInstallationFailed,
                format!("Falha ao conectar à CDN para download ({url}): {e}"),
            )
        })?;

    if cancel_flag.load(Ordering::Acquire) {
        return Err(cancelled_download_error(dest));
    }

    let mut reader = response.into_reader();
    let temp_dest = dest.with_extension("tmp_download");
    let mut file = std::fs::File::create(&temp_dest).map_err(|_| CoreError::io())?;
    let mut hasher = sha2::Sha256::default();
    let mut buffer = [0u8; 65536];
    let mut total_bytes: u64 = 0;

    loop {
        if cancel_flag.load(Ordering::Acquire) {
            drop(file);
            let _ = std::fs::remove_file(&temp_dest);
            return Err(cancelled_download_error(dest));
        }
        let bytes_read = match std::io::Read::read(&mut reader, &mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&temp_dest);
                if cancel_flag.load(Ordering::Acquire) {
                    return Err(cancelled_download_error(dest));
                }
                return Err(CoreError::new(
                    ErrorCode::CapabilityInstallationFailed,
                    format!("Interrupção no streaming de download: {e}"),
                ));
            }
        };
        if cancel_flag.load(Ordering::Acquire) {
            drop(file);
            let _ = std::fs::remove_file(&temp_dest);
            return Err(cancelled_download_error(dest));
        }
        total_bytes = total_bytes.saturating_add(bytes_read as u64);
        if total_bytes > max_bytes {
            drop(file);
            let _ = std::fs::remove_file(&temp_dest);
            return Err(CoreError::new(
                ErrorCode::ResourceLimit,
                format!(
                    "O download de {} excedeu o limite máximo de {} bytes.",
                    dest.display(),
                    max_bytes
                ),
            ));
        }
        use sha2::Digest;
        hasher.update(&buffer[..bytes_read]);
        if std::io::Write::write_all(&mut file, &buffer[..bytes_read]).is_err() {
            drop(file);
            let _ = std::fs::remove_file(&temp_dest);
            return Err(CoreError::io());
        }
    }

    let _ = std::io::Write::flush(&mut file);
    drop(file);

    if cancel_flag.load(Ordering::Acquire) {
        let _ = std::fs::remove_file(&temp_dest);
        return Err(cancelled_download_error(dest));
    }

    if let Some(expected) = expected_sha256 {
        use sha2::Digest;
        let calculated = format!("{:x}", hasher.finalize());
        if calculated.to_lowercase() != expected.to_lowercase() {
            let _ = std::fs::remove_file(&temp_dest);
            return Err(CoreError::new(
                ErrorCode::IntegrityViolation,
                format!(
                    "Checksum SHA-256 inválido para {}. Esperado: {}, Calculado: {}",
                    dest.display(),
                    expected,
                    calculated
                ),
            ));
        }
    }

    std::fs::rename(&temp_dest, dest).map_err(|_| {
        let _ = std::fs::remove_file(&temp_dest);
        CoreError::io()
    })?;
    Ok(())
}

/// Inicia a instalação de um superpoder documental.
pub fn install_capability(
    request: InstallCapabilityRequest,
) -> CoreResult<InstallCapabilityResult> {
    let root = runtime_root();

    match request.capability_id.as_str() {
        "translation.neural" => {
            if is_translation_installed(&root) {
                return Ok(InstallCapabilityResult {
                    success: true,
                    message: Some(
                        "O Tradutor Privado já está instalado e pronto para uso.".to_string(),
                    ),
                });
            }

            let (_guard, cancel_flag) = ActiveDownloadGuard::register(&request.capability_id)?;
            let models_dir = resolve_models_dir(&root);
            let target_dir = models_dir.join("opus-mt-tc-big-en-pt");
            let staging_dir = models_dir.join(".staging_opus-mt-tc-big-en-pt");

            let _ = std::fs::remove_dir_all(&staging_dir);
            std::fs::create_dir_all(&staging_dir).map_err(|_| CoreError::io())?;

            const MAX_SPM_BYTES: u64 = 16 * 1024 * 1024;
            const MAX_VOCAB_BYTES: u64 = 16 * 1024 * 1024;
            const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
            const MAX_MODEL_BIN_BYTES: u64 = 1024 * 1024 * 1024;

            let base_url = "https://huggingface.co/Helsinki-NLP/opus-mt-tc-big-en-pt/resolve/main";
            let files_to_download: [(&str, Option<&str>, u64); 5] = [
                ("source.spm", None, MAX_SPM_BYTES),
                ("target.spm", None, MAX_SPM_BYTES),
                ("shared_vocabulary.json", None, MAX_VOCAB_BYTES),
                ("config.json", None, MAX_CONFIG_BYTES),
                (
                    "model.bin",
                    Some("d3b0ef8776b4950f9d9043698173b2099b8d3b100f13d422df9a153fba2b76a2"),
                    MAX_MODEL_BIN_BYTES,
                ),
            ];

            for (filename, sha, max_bytes) in files_to_download {
                let url = format!("{base_url}/{filename}");
                let dest = staging_dir.join(filename);
                if let Err(err) =
                    download_file_with_sha256(&url, &dest, sha, max_bytes, &cancel_flag)
                {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    return Err(err);
                }
            }

            for json_name in ["shared_vocabulary.json", "config.json"] {
                let json_bytes = match std::fs::read(staging_dir.join(json_name)) {
                    Ok(bytes) => bytes,
                    Err(_) => {
                        let _ = std::fs::remove_dir_all(&staging_dir);
                        return Err(CoreError::io());
                    }
                };
                let parsed: serde_json::Value = match serde_json::from_slice(&json_bytes) {
                    Ok(value) => value,
                    Err(_) => {
                        let _ = std::fs::remove_dir_all(&staging_dir);
                        return Err(CoreError::new(
                            ErrorCode::IntegrityViolation,
                            format!("Arquivo de configuração/vocabulário inválido: {json_name}"),
                        ));
                    }
                };
                if !parsed.as_object().is_some_and(|obj| !obj.is_empty()) {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    return Err(CoreError::new(
                        ErrorCode::IntegrityViolation,
                        format!("Estrutura JSON inesperada em {json_name}"),
                    ));
                }
            }

            // Grava manifesto local do modelo
            let manifest_content = r#"{
  "formatVersion": 1,
  "id": "opus-mt-tc-big-en-pt",
  "name": "OPUS-MT TC Big Inglês para Português",
  "family": "opus-mt-tc-big",
  "quantization": "float32",
  "sourceLanguages": ["en"],
  "targetLanguages": ["pt", "pt-BR"],
  "license": "CC-BY-4.0",
  "artifact": "model.bin",
  "sha256": "d3b0ef8776b4950f9d9043698173b2099b8d3b100f13d422df9a153fba2b76a2",
  "tokenizer": {
    "type": "sentencepiece-pair",
    "sourceModel": "source.spm",
    "targetModel": "target.spm",
    "appendEos": true,
    "targetPrefixes": {
      "pt": "",
      "pt-BR": ""
    }
  }
}"#;
            let manifest_path = staging_dir.join("nexohub-model.json");
            std::fs::write(&manifest_path, manifest_content).map_err(|_| CoreError::io())?;

            // Promoção atômica
            let _ = std::fs::remove_dir_all(&target_dir);
            std::fs::rename(&staging_dir, &target_dir).map_err(|_| CoreError::io())?;

            Ok(InstallCapabilityResult {
                success: true,
                message: Some("Tradutor Privado instalado e ativado com sucesso!".to_string()),
            })
        }
        "ocr.vision" => {
            if is_ocr_installed(&root) {
                Ok(InstallCapabilityResult {
                    success: true,
                    message: Some(
                        "Leitor de Documentos Digitalizados (OCR) verificado e pronto para uso."
                            .to_string(),
                    ),
                })
            } else {
                Err(CoreError::new(
                    ErrorCode::CapabilityInstallationFailed,
                    "O runtime local de OCR não foi encontrado. Prepare o ambiente Python local (ou configure NEXOHUB_PYTHON_DIR) e clique em 'Verificar novamente'.",
                ))
            }
        }
        "text.deep_review" => {
            if is_review_installed(&root) {
                Ok(InstallCapabilityResult {
                    success: true,
                    message: Some(
                        "Revisor Gramatical Profundo verificado e pronto para uso.".to_string(),
                    ),
                })
            } else {
                Err(CoreError::new(
                    ErrorCode::CapabilityInstallationFailed,
                    "O runtime local do Revisor Gramatical (LanguageTool) não foi encontrado. Instale os arquivos locais (ou configure NEXOHUB_LANGUAGETOOL_DIR) e clique em 'Verificar novamente'.",
                ))
            }
        }
        "pdf.super_compress" => {
            if is_compress_installed(&root) {
                Ok(InstallCapabilityResult {
                    success: true,
                    message: Some(
                        "Super-Compactador de PDFs verificado e pronto para uso.".to_string(),
                    ),
                })
            } else {
                Err(CoreError::new(
                    ErrorCode::CapabilityInstallationFailed,
                    "O runtime local do Super-Compactador de PDFs não foi encontrado na pasta de runtime configurada.",
                ))
            }
        }
        "office.suite" => {
            if is_office_installed(&root) {
                return Ok(InstallCapabilityResult {
                    success: true,
                    message: Some(
                        "O Superpoder Office já está instalado e pronto para uso.".to_string(),
                    ),
                });
            }
            if let Some(archive_url) = env::var("NEXOHUB_OFFICE_DOWNLOAD_URL")
                .ok()
                .filter(|v| !v.is_empty())
            {
                let expected_sha = env::var("NEXOHUB_OFFICE_ARCHIVE_SHA256")
                    .ok()
                    .filter(|v| !v.is_empty());
                let office_dir = env::var_os("NEXOHUB_OFFICE_DIR")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| root.join("office"));
                let staging_archive = office_dir.with_extension("download.zip");
                let staging_dir = office_dir.with_extension("staging");
                let _ = std::fs::remove_file(&staging_archive);
                let _ = std::fs::remove_dir_all(&staging_dir);

                const MAX_OFFICE_ARCHIVE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
                const MAX_OFFICE_ARCHIVE_UNCOMPRESSED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
                const MAX_OFFICE_ZIP_ENTRIES: usize = 50_000;
                const MAX_OFFICE_ZIP_EXPANSION_RATIO: u64 = 100;
                let (_guard, cancel_flag) = ActiveDownloadGuard::register(&request.capability_id)?;
                if let Err(err) = download_file_with_sha256(
                    &archive_url,
                    &staging_archive,
                    expected_sha.as_deref(),
                    MAX_OFFICE_ARCHIVE_BYTES,
                    &cancel_flag,
                ) {
                    let _ = std::fs::remove_file(&staging_archive);
                    return Err(err);
                }

                let extract_res = crate::office_engine::extract_verified_zip_archive_with_limits(
                    &staging_archive,
                    &staging_dir,
                    MAX_OFFICE_ZIP_ENTRIES,
                    MAX_OFFICE_ARCHIVE_UNCOMPRESSED_BYTES,
                    MAX_OFFICE_ZIP_EXPANSION_RATIO,
                );
                let _ = std::fs::remove_file(&staging_archive);
                if let Err(err) = extract_res {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    return Err(err);
                }

                if crate::office_engine::resolve_office_executable_in_dir(&staging_dir).is_none() {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    return Err(CoreError::new(
                        ErrorCode::CapabilityInstallationFailed,
                        "Pacote Office extraído, mas o executável LibreOffice esperado não foi encontrado.",
                    ));
                }

                let _ = std::fs::remove_dir_all(&office_dir);
                std::fs::rename(&staging_dir, &office_dir).map_err(|_| {
                    let _ = std::fs::remove_dir_all(&staging_dir);
                    CoreError::io()
                })?;

                if !is_office_installed(&root) {
                    return Err(CoreError::new(
                        ErrorCode::CapabilityInstallationFailed,
                        "Pacote Office extraído, mas o executável LibreOffice esperado não foi encontrado.",
                    ));
                }

                return Ok(InstallCapabilityResult {
                    success: true,
                    message: Some(
                        "Superpoder Suíte Office (LibreOffice) instalado e pronto para uso."
                            .to_string(),
                    ),
                });
            }
            #[cfg(target_os = "windows")]
            {
                let status = std::process::Command::new("winget")
                    .args([
                        "install",
                        "--id",
                        "TheDocumentFoundation.LibreOffice",
                        "-e",
                        "--silent",
                        "--accept-package-agreements",
                        "--accept-source-agreements",
                    ])
                    .status();
                if let Ok(exit) = status
                    && exit.success()
                    && is_office_installed(&root)
                {
                    return Ok(InstallCapabilityResult {
                        success: true,
                        message: Some(
                            "Superpoder Suíte Office (LibreOffice) instalado e pronto para uso."
                                .to_string(),
                        ),
                    });
                }
            }
            Err(CoreError::new(
                ErrorCode::CapabilityInstallationFailed,
                "Não foi possível instalar o Superpoder Suíte Office automaticamente. Instale o LibreOffice para Windows (ou configure NEXOHUB_OFFICE_DIR) e clique em 'Verificar novamente'.",
            ))
        }
        _ => Err(CoreError::new(
            ErrorCode::CapabilityNotFound,
            format!("Superpoder desconhecido: {}", request.capability_id),
        )),
    }
}

/// Cancela um download em andamento.
pub fn cancel_capability_download(
    request: CancelCapabilityDownloadRequest,
) -> CoreResult<CancelCapabilityDownloadResult> {
    let map = ACTIVE_CAPABILITY_DOWNLOADS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(flag) = map.get(&request.capability_id) {
        flag.store(true, Ordering::Release);
        return Ok(CancelCapabilityDownloadResult { success: true });
    }
    Ok(CancelCapabilityDownloadResult { success: false })
}

/// Desinstala um superpoder e libera o espaço em disco correspondente.
pub fn uninstall_capability(
    request: UninstallCapabilityRequest,
) -> CoreResult<UninstallCapabilityResult> {
    let root = runtime_root();
    let (target_dir, estimated_size) = match request.capability_id.as_str() {
        "translation.neural" => {
            let dir = resolve_models_dir(&root).join("opus-mt-tc-big-en-pt");
            (dir, 367_001_600u64)
        }
        "text.deep_review" => {
            let dir = env::var_os("NEXOHUB_LANGUAGETOOL_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| root.join("languagetool"));
            (dir, 188_743_680u64)
        }
        "pdf.super_compress" => (root.join("compression"), 41_943_040u64),
        "ocr.vision" => (root.join("ocr"), 157_286_400u64),
        "office.suite" => (
            env::var_os("NEXOHUB_OFFICE_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| root.join("office")),
            293_601_280u64,
        ),
        _ => {
            return Err(CoreError::new(
                ErrorCode::CapabilityNotFound,
                format!("Superpoder não encontrado: {}", request.capability_id),
            ));
        }
    };

    let mut freed = 0;
    if target_dir.exists() {
        // Se a pasta existir, calcula o tamanho ou remove
        if std::fs::remove_dir_all(&target_dir).is_ok() {
            freed = estimated_size;
        }
    }

    Ok(UninstallCapabilityResult {
        success: true,
        freed_bytes: freed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use sha2::Digest;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    struct TestEnvGuard {
        saved: Vec<(&'static str, Option<std::ffi::OsString>)>,
    }

    impl TestEnvGuard {
        fn capture(keys: &[&'static str]) -> Self {
            let saved = keys.iter().map(|&k| (k, env::var_os(k))).collect();
            Self { saved }
        }

        fn set(&self, key: &str, value: impl AsRef<std::ffi::OsStr>) {
            unsafe {
                env::set_var(key, value);
            }
        }

        fn remove(&self, key: &str) {
            unsafe {
                env::remove_var(key);
            }
        }
    }

    impl Drop for TestEnvGuard {
        fn drop(&mut self) {
            for (key, value) in self.saved.drain(..) {
                unsafe {
                    match value {
                        Some(v) => env::set_var(key, v),
                        None => env::remove_var(key),
                    }
                }
            }
        }
    }

    fn crc32_ieee(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn build_test_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut archive = Vec::new();
        let mut central_dir = Vec::new();

        for (name, data) in entries {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(data).expect("deflate write");
            let compressed = encoder.finish().expect("deflate finish");
            let crc = crc32_ieee(data);
            let local_offset = archive.len() as u32;

            // Local file header
            archive.extend_from_slice(b"PK\x03\x04");
            archive.extend_from_slice(&20u16.to_le_bytes());
            archive.extend_from_slice(&0u16.to_le_bytes());
            archive.extend_from_slice(&8u16.to_le_bytes());
            archive.extend_from_slice(&0u16.to_le_bytes());
            archive.extend_from_slice(&0u16.to_le_bytes());
            archive.extend_from_slice(&crc.to_le_bytes());
            archive.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            archive.extend_from_slice(&(data.len() as u32).to_le_bytes());
            archive.extend_from_slice(&(name.len() as u16).to_le_bytes());
            archive.extend_from_slice(&0u16.to_le_bytes());
            archive.extend_from_slice(name.as_bytes());
            archive.extend_from_slice(&compressed);

            // Central directory header
            central_dir.extend_from_slice(b"PK\x01\x02");
            central_dir.extend_from_slice(&20u16.to_le_bytes());
            central_dir.extend_from_slice(&20u16.to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes());
            central_dir.extend_from_slice(&8u16.to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes());
            central_dir.extend_from_slice(&crc.to_le_bytes());
            central_dir.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            central_dir.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central_dir.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes());
            central_dir.extend_from_slice(&0u32.to_le_bytes());
            central_dir.extend_from_slice(&local_offset.to_le_bytes());
            central_dir.extend_from_slice(name.as_bytes());
        }

        let cd_offset = archive.len() as u32;
        let cd_size = central_dir.len() as u32;
        archive.extend_from_slice(&central_dir);

        // EOCD
        archive.extend_from_slice(b"PK\x05\x06");
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        archive.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        archive.extend_from_slice(&cd_size.to_le_bytes());
        archive.extend_from_slice(&cd_offset.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive
    }

    #[test]
    fn lists_expected_superpowers_without_technical_jargon() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let res = list_capabilities(ListCapabilitiesRequest::default()).expect("list deve suceder");
        assert_eq!(res.capabilities.len(), 5);

        let titles: Vec<_> = res.capabilities.iter().map(|c| c.title.as_str()).collect();
        assert!(titles.contains(&"Tradutor de Documentos com Inteligência Privada"));
        assert!(titles.contains(&"Leitor de Documentos Digitalizados (OCR)"));
        assert!(titles.contains(&"Revisor Gramatical Profundo"));
        assert!(titles.contains(&"Super-Compactador de PDFs"));
        assert!(titles.contains(&"Conversor Profissional Office (Word, Excel, PowerPoint)"));

        // Garante que não há jargões técnicos em títulos ou resumos
        for cap in &res.capabilities {
            assert!(!cap.title.to_lowercase().contains("jvm"));
            assert!(!cap.title.to_lowercase().contains("onnx"));
            assert!(!cap.title.to_lowercase().contains("seq2seq"));
            assert!(!cap.summary.to_lowercase().contains("ctranslate2"));
            assert!(cap.disk_size_bytes > 0);
        }
    }

    #[test]
    fn rejects_unknown_capability() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let err = install_capability(InstallCapabilityRequest {
            capability_id: "invalid_cap".to_string(),
        })
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::CapabilityNotFound);
    }

    #[test]
    fn handles_already_installed_gracefully() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Se a tradução já estiver instalada (como no nosso ambiente de teste), retorna sucesso sem re-baixar
        let root = runtime_root();
        if is_translation_installed(&root) {
            let res = install_capability(InstallCapabilityRequest {
                capability_id: "translation.neural".to_string(),
            })
            .expect("deve suceder para módulo já instalado");
            assert!(res.success);
            assert!(res.message.unwrap().contains("já está instalado"));
        }
    }

    #[test]
    fn detects_nested_and_flat_languagetool_jar_layout() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base =
            std::env::temp_dir().join(format!("nexohub-lt-layout-test-{}", uuid::Uuid::new_v4()));
        let nested_root = base.join("nested");
        let nested_jar = nested_root
            .join("languagetool")
            .join("languagetool")
            .join("languagetool-commandline.jar");
        std::fs::create_dir_all(nested_jar.parent().expect("parent")).expect("create nested dir");
        std::fs::write(&nested_jar, b"fake-jar").expect("write nested jar");

        let flat_root = base.join("flat");
        let flat_jar = flat_root
            .join("languagetool")
            .join("languagetool-commandline.jar");
        std::fs::create_dir_all(flat_jar.parent().expect("parent")).expect("create flat dir");
        std::fs::write(&flat_jar, b"fake-jar").expect("write flat jar");

        let nested_ok = is_review_installed(&nested_root);
        let flat_ok = is_review_installed(&flat_root);
        let _ = std::fs::remove_dir_all(&base);

        assert!(nested_ok, "deve detectar layout aninhado do LanguageTool");
        assert!(flat_ok, "deve detectar layout plano do LanguageTool");
    }

    #[test]
    fn detects_translation_via_configure_models_dir_and_env_var() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let guard =
            TestEnvGuard::capture(&["NEXOHUB_TRANSLATION_MODELS_DIR", "NEXOHUB_MODELS_DIR"]);
        guard.remove("NEXOHUB_TRANSLATION_MODELS_DIR");
        guard.remove("NEXOHUB_MODELS_DIR");

        let base =
            std::env::temp_dir().join(format!("nexohub-models-test-{}", uuid::Uuid::new_v4()));
        let empty_root = base.join("empty_runtime");
        let override_dir = base.join("override_models");
        let env_dir = base.join("env_models");

        for dir in [&override_dir, &env_dir] {
            let model = dir.join("opus-mt-tc-big-en-pt");
            std::fs::create_dir_all(&model).expect("create model dir");
            std::fs::write(model.join("model.bin"), b"bin").expect("write model");
            std::fs::write(model.join("source.spm"), b"spm").expect("write spm");
        }
        std::fs::create_dir_all(&empty_root).expect("create empty root");

        let ok_via_override =
            is_translation_installed_with_override(&empty_root, Some(&override_dir));

        guard.set("NEXOHUB_TRANSLATION_MODELS_DIR", base.join("missing"));
        let false_when_env_missing =
            is_translation_installed_with_override(&empty_root, Some(&override_dir));

        guard.set("NEXOHUB_TRANSLATION_MODELS_DIR", &env_dir);
        let ok_via_env = is_translation_installed_with_override(&empty_root, Some(&override_dir));

        drop(guard);
        let _ = std::fs::remove_dir_all(&base);

        assert!(
            ok_via_override,
            "deve detectar modelo configurado via override"
        );
        assert!(
            !false_when_env_missing,
            "NEXOHUB_TRANSLATION_MODELS_DIR explícito deve sobrescrever o override"
        );
        assert!(
            ok_via_env,
            "deve detectar modelo via NEXOHUB_TRANSLATION_MODELS_DIR"
        );
    }

    #[test]
    fn install_office_extracts_verified_zip_and_marks_installed() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let guard = TestEnvGuard::capture(&[
            "NEXOHUB_RUNTIME_DIR",
            "NEXOHUB_OFFICE_DIR",
            "NEXOHUB_OFFICE_DOWNLOAD_URL",
            "NEXOHUB_OFFICE_ARCHIVE_SHA256",
        ]);

        let base =
            std::env::temp_dir().join(format!("nexohub-office-install-{}", uuid::Uuid::new_v4()));
        let root = base.join("runtime");
        let office_dir = root.join("office");
        std::fs::create_dir_all(&root).expect("create root");

        let zip_bytes = build_test_zip(&[("program/soffice.exe", b"MZ-synthetic-soffice")]);
        let sha256 = format!("{:x}", sha2::Sha256::digest(&zip_bytes));

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral http");
        let addr = listener.local_addr().expect("local addr");
        let server_bytes = zip_bytes.clone();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 1024];
                let _ = stream.read(&mut req_buf);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    server_bytes.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&server_bytes);
                let _ = stream.flush();
            }
        });

        guard.set("NEXOHUB_RUNTIME_DIR", &root);
        guard.set("NEXOHUB_OFFICE_DIR", &office_dir);
        guard.set(
            "NEXOHUB_OFFICE_DOWNLOAD_URL",
            format!("http://{addr}/office.zip"),
        );
        guard.set("NEXOHUB_OFFICE_ARCHIVE_SHA256", &sha256);

        let res = install_capability(InstallCapabilityRequest {
            capability_id: "office.suite".to_string(),
        });
        let _ = handle.join();

        let archive_path = office_dir.with_extension("download.zip");
        let soffice_path = office_dir.join("program").join("soffice.exe");
        let installed = is_office_installed(&root);
        let archive_still_exists = archive_path.exists();
        let soffice_exists = soffice_path.is_file();

        drop(guard);
        let _ = std::fs::remove_dir_all(&base);

        let result = res.expect("install_capability office.suite deve suceder");
        assert!(result.success);
        assert!(
            !archive_still_exists,
            "office.download.zip deve ser removido após extração"
        );
        assert!(
            soffice_exists,
            "office/program/soffice.exe deve existir após extração"
        );
        assert!(installed, "is_office_installed(&root) deve ser true");
    }

    #[test]
    fn install_office_preserves_existing_dir_when_archive_lacks_executable() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let guard = TestEnvGuard::capture(&[
            "NEXOHUB_RUNTIME_DIR",
            "NEXOHUB_OFFICE_DIR",
            "NEXOHUB_OFFICE_DOWNLOAD_URL",
            "NEXOHUB_OFFICE_ARCHIVE_SHA256",
        ]);

        let base =
            std::env::temp_dir().join(format!("nexohub-office-preserve-{}", uuid::Uuid::new_v4()));
        let root = base.join("runtime");
        let office_dir = root.join("office");
        std::fs::create_dir_all(&office_dir).expect("create existing office dir");
        std::fs::write(office_dir.join("marker.txt"), b"keep-me").expect("write marker");

        let zip_bytes = build_test_zip(&[("README.txt", b"no soffice here")]);
        let sha256 = format!("{:x}", sha2::Sha256::digest(&zip_bytes));

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral http");
        let addr = listener.local_addr().expect("local addr");
        let server_bytes = zip_bytes;
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 1024];
                let _ = stream.read(&mut req_buf);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    server_bytes.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&server_bytes);
                let _ = stream.flush();
            }
        });

        guard.set("NEXOHUB_RUNTIME_DIR", &root);
        guard.set("NEXOHUB_OFFICE_DIR", &office_dir);
        guard.set(
            "NEXOHUB_OFFICE_DOWNLOAD_URL",
            format!("http://{addr}/office-missing-exe.zip"),
        );
        guard.set("NEXOHUB_OFFICE_ARCHIVE_SHA256", &sha256);

        let err = install_capability(InstallCapabilityRequest {
            capability_id: "office.suite".to_string(),
        })
        .unwrap_err();
        let _ = handle.join();

        let marker_exists = office_dir.join("marker.txt").is_file();
        let staging_exists = office_dir.with_extension("staging").exists();

        drop(guard);
        let _ = std::fs::remove_dir_all(&base);

        assert_eq!(err.code, ErrorCode::CapabilityInstallationFailed);
        assert!(
            marker_exists,
            "diretório office existente não deve ser removido antes de validar soffice no staging"
        );
        assert!(!staging_exists, "staging deve ser limpo em caso de falha");
    }

    #[test]
    fn rejects_noop_install_when_runtime_absent() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let guard = TestEnvGuard::capture(&[
            "NEXOHUB_RUNTIME_DIR",
            "NEXOHUB_PYTHON_DIR",
            "NEXOHUB_LANGUAGETOOL_DIR",
        ]);

        let base =
            std::env::temp_dir().join(format!("nexohub-noop-absent-{}", uuid::Uuid::new_v4()));
        let empty_root = base.join("empty_runtime");
        std::fs::create_dir_all(&empty_root).expect("create empty root");

        guard.set("NEXOHUB_RUNTIME_DIR", &empty_root);
        guard.set("NEXOHUB_PYTHON_DIR", empty_root.join("missing_python"));
        guard.set("NEXOHUB_LANGUAGETOOL_DIR", empty_root.join("missing_lt"));

        for cap_id in ["ocr.vision", "text.deep_review", "pdf.super_compress"] {
            let err = install_capability(InstallCapabilityRequest {
                capability_id: cap_id.to_string(),
            })
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::CapabilityInstallationFailed,
                "capacidade '{cap_id}' ausente não pode retornar sucesso falso"
            );
        }

        // Diretório NEXOHUB_PYTHON_DIR vazio também deve ser recusado para ocr.vision
        let py_dir = empty_root.join("python");
        std::fs::create_dir_all(&py_dir).expect("empty py dir");
        guard.set("NEXOHUB_PYTHON_DIR", &py_dir);
        assert!(
            !is_ocr_installed(&empty_root),
            "NEXOHUB_PYTHON_DIR vazio deve retornar false em is_ocr_installed"
        );
        let empty_py_err = install_capability(InstallCapabilityRequest {
            capability_id: "ocr.vision".to_string(),
        })
        .unwrap_err();
        assert_eq!(empty_py_err.code, ErrorCode::CapabilityInstallationFailed);

        // Quando os runtimes reais existem, as verificações confirmam instalação
        let lt_dir = empty_root.join("languagetool");
        let compress_dir = empty_root.join("compression");
        let py_scripts = py_dir.join("Scripts");
        std::fs::create_dir_all(&py_scripts).expect("py scripts dir");
        std::fs::write(py_scripts.join("python.exe"), b"stub").expect("py exe");
        std::fs::create_dir_all(&lt_dir).expect("lt dir");
        std::fs::write(lt_dir.join("languagetool-commandline.jar"), b"jar").expect("lt jar");
        std::fs::create_dir_all(&compress_dir).expect("compress dir");
        guard.set("NEXOHUB_LANGUAGETOOL_DIR", &lt_dir);

        for cap_id in ["ocr.vision", "text.deep_review", "pdf.super_compress"] {
            let ok = install_capability(InstallCapabilityRequest {
                capability_id: cap_id.to_string(),
            })
            .expect("capacidade presente deve validar com sucesso");
            assert!(ok.success);
        }

        drop(guard);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cancel_capability_download_aborts_active_flag() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let guard = TestEnvGuard::capture(&[
            "NEXOHUB_RUNTIME_DIR",
            "NEXOHUB_OFFICE_DIR",
            "NEXOHUB_OFFICE_DOWNLOAD_URL",
            "NEXOHUB_OFFICE_ARCHIVE_SHA256",
        ]);

        // 1. Transição imediata da flag atômica registrada + limpeza RAII no drop
        {
            let (dl_guard, flag) =
                ActiveDownloadGuard::register("test.cap").expect("registrar token");
            assert!(!flag.load(Ordering::Acquire));
            let res = cancel_capability_download(CancelCapabilityDownloadRequest {
                capability_id: "test.cap".to_string(),
            })
            .expect("cancelamento deve retornar Ok");
            assert!(res.success);
            assert!(
                flag.load(Ordering::Acquire),
                "flag atômica deve transicionar imediatamente para true"
            );
            drop(dl_guard);
        }
        let absent = cancel_capability_download(CancelCapabilityDownloadRequest {
            capability_id: "test.cap".to_string(),
        })
        .expect("cancelamento sem token ativo retorna Ok(false)");
        assert!(!absent.success);

        // 2. Aborto de download HTTP em curso e remoção do arquivo parcial
        let base = std::env::temp_dir().join(format!("nexohub-cancel-dl-{}", uuid::Uuid::new_v4()));
        let root = base.join("runtime");
        let office_dir = root.join("office");
        std::fs::create_dir_all(&root).expect("create root");

        let zip_bytes = build_test_zip(&[("program/soffice.exe", b"MZ-synthetic-soffice")]);
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral http");
        let addr = listener.local_addr().expect("local addr");
        let (first_chunk_tx, first_chunk_rx) = std::sync::mpsc::channel::<()>();

        let server_bytes = zip_bytes;
        let server_handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 1024];
                let _ = stream.read(&mut req_buf);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    server_bytes.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let split = (server_bytes.len() / 2).max(1);
                let _ = stream.write_all(&server_bytes[..split]);
                let _ = stream.flush();
                let _ = first_chunk_tx.send(());
                std::thread::sleep(std::time::Duration::from_millis(250));
                let _ = stream.write_all(&server_bytes[split..]);
                let _ = stream.flush();
            }
        });

        guard.set("NEXOHUB_RUNTIME_DIR", &root);
        guard.set("NEXOHUB_OFFICE_DIR", &office_dir);
        guard.set(
            "NEXOHUB_OFFICE_DOWNLOAD_URL",
            format!("http://{addr}/slow-office.zip"),
        );
        guard.remove("NEXOHUB_OFFICE_ARCHIVE_SHA256");

        let install_handle = std::thread::spawn(|| {
            install_capability(InstallCapabilityRequest {
                capability_id: "office.suite".to_string(),
            })
        });

        first_chunk_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("servidor deve enviar primeiro chunk");
        std::thread::sleep(std::time::Duration::from_millis(30));

        let cancel_res = cancel_capability_download(CancelCapabilityDownloadRequest {
            capability_id: "office.suite".to_string(),
        })
        .expect("cancelamento deve retornar Ok");
        assert!(cancel_res.success);

        let install_res = install_handle.join().expect("thread join");
        let _ = server_handle.join();

        let archive_path = office_dir.with_extension("download.zip");
        let partial_path = archive_path.with_extension("tmp_download");
        let partial_exists = partial_path.exists();
        let archive_exists = archive_path.exists();

        drop(guard);
        let _ = std::fs::remove_dir_all(&base);

        let err = install_res.expect_err("download cancelado deve retornar erro");
        assert_eq!(err.code, ErrorCode::CapabilityInstallationFailed);
        assert!(
            !partial_exists,
            "arquivo parcial .tmp_download deve ser removido após cancelamento"
        );
        assert!(
            !archive_exists,
            "arquivo final .zip não deve existir após cancelamento"
        );
    }
}
