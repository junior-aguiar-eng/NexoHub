mod cloud_identity;
use cloud_identity::{
    cloud_account_request, cloud_identity_profile, cloud_identity_sign_in, cloud_identity_sign_out,
};
use nexohub_core::CoreError;
use nexohub_core::anchor_tools::{CreateAnchorRequest, ListAnchorsRequest};
use nexohub_core::commands::{
    CreateProjectRequest, GetDocumentRequest, ImportDocumentBytesRequest, ImportDocumentRequest,
    ListArtifactsRequest, ListDocumentsRequest, OpenProjectRequest, ReadArtifactBytesRequest,
    RecordLauncherResultRequest,
};
use nexohub_core::domain::{Anchor, Artifact, Document, ImportedDocument, Overlay, Project};
use nexohub_core::language_tool::{ReviewTextRequest, ReviewTextResult};
use nexohub_core::overlay_tools::{CreatePdfOverlayRequest, ListPdfOverlaysRequest};
use nexohub_core::pdf_tools::{CompressPdfRequest, OrganizePdfRequest, PdfToolResult};
use nexohub_core::text_tools::{CreateTextRevisionRequest, TextToolResult};
use serde::{Deserialize, Serialize};
use tauri::{Manager, path::BaseDirectory};

#[tauri::command]
fn create_project(request: CreateProjectRequest) -> Result<Project, CoreError> {
    nexohub_core::commands::create_project(request)
}

#[tauri::command]
fn open_project(request: OpenProjectRequest) -> Result<Project, CoreError> {
    nexohub_core::commands::open_project(request)
}

#[tauri::command]
fn import_document(request: ImportDocumentRequest) -> Result<ImportedDocument, CoreError> {
    nexohub_core::commands::import_document(request)
}

#[tauri::command]
fn import_document_bytes(
    request: ImportDocumentBytesRequest,
) -> Result<ImportedDocument, CoreError> {
    nexohub_core::commands::import_document_bytes(request)
}

#[tauri::command]
fn read_artifact_bytes(request: ReadArtifactBytesRequest) -> Result<Vec<u8>, CoreError> {
    nexohub_core::commands::read_artifact_bytes(request)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveLauncherOutputRequest {
    file_name: String,
    bytes: Vec<u8>,
}

fn validate_export_name(name: &str) -> Result<&'static str, CoreError> {
    if name.is_empty()
        || name.len() > 180
        || name.chars().any(|ch| ch == '/' || ch == '\\' || ch == '\0')
    {
        return Err(CoreError::new(
            nexohub_core::ErrorCode::InvalidArgument,
            "Nome de arquivo inválido para exportação.",
        ));
    }
    let lower = name.to_ascii_lowercase();
    match lower.rsplit_once('.').map(|(_, extension)| extension) {
        Some("pdf") => Ok("pdf"),
        Some("zip") => Ok("zip"),
        Some("txt") => Ok("txt"),
        Some("png") => Ok("png"),
        Some("jpg") => Ok("jpg"),
        Some("jpeg") => Ok("jpeg"),
        Some("webp") => Ok("webp"),
        Some("md") => Ok("md"),
        Some("docx") => Ok("docx"),
        Some("xlsx") => Ok("xlsx"),
        Some("pptx") => Ok("pptx"),
        Some("csv") => Ok("csv"),
        Some("json") => Ok("json"),
        _ => Err(CoreError::new(
            nexohub_core::ErrorCode::InvalidArgument,
            "Formato de exportação inválido.",
        )),
    }
}

fn write_launcher_bytes(destination: &std::path::Path, bytes: &[u8]) -> Result<(), CoreError> {
    use std::io::Write;
    match nexohub_core::atomic_file::write_atomic(destination, |output| output.write_all(bytes)) {
        Ok(nexohub_core::atomic_file::AtomicWriteOutcome::Published) => Ok(()),
        Ok(nexohub_core::atomic_file::AtomicWriteOutcome::DestinationExists) | Err(_) => {
            Err(CoreError::new(
                nexohub_core::ErrorCode::StorageIo,
                "Não foi possível salvar o resultado no local escolhido.",
            ))
        }
    }
}

#[tauri::command]
async fn save_launcher_output(
    app: tauri::AppHandle,
    request: SaveLauncherOutputRequest,
) -> Result<Option<String>, CoreError> {
    use tauri_plugin_dialog::DialogExt;

    let extension = validate_export_name(&request.file_name)?;
    if request.bytes.is_empty() || request.bytes.len() > 256 * 1024 * 1024 {
        return Err(CoreError::new(
            nexohub_core::ErrorCode::ResourceLimit,
            "O resultado excede o limite de exportação.",
        ));
    }
    let target_path = if let Some(e2e_dir) = resolve_e2e_dialog_dir() {
        let file_name = std::path::Path::new(&request.file_name)
            .file_name()
            .ok_or_else(|| {
                CoreError::new(
                    nexohub_core::ErrorCode::InvalidArgument,
                    "Nome de arquivo inválido para exportação.",
                )
            })?;
        e2e_dir.join(file_name)
    } else {
        let selected = app
            .dialog()
            .file()
            .set_file_name(&request.file_name)
            .add_filter("Resultado NexoHub", &[extension])
            .blocking_save_file();
        let Some(selected) = selected else {
            return Ok(None);
        };
        selected
            .as_path()
            .ok_or_else(|| {
                CoreError::new(
                    nexohub_core::ErrorCode::InvalidArgument,
                    "Caminho de exportação inválido.",
                )
            })?
            .to_path_buf()
    };
    let granted = nexohub_core::grant_broker::grant_path(&target_path)?;
    let destination = nexohub_core::grant_broker::require_granted(&granted)?;
    write_launcher_bytes(&destination, &request.bytes)?;
    Ok(Some(destination.to_string_lossy().into_owned()))
}

#[tauri::command]
fn record_launcher_result(
    request: RecordLauncherResultRequest,
) -> Result<PdfToolResult, CoreError> {
    nexohub_core::commands::record_launcher_result(request)
}

#[tauri::command]
fn list_documents(request: ListDocumentsRequest) -> Result<Vec<Document>, CoreError> {
    nexohub_core::commands::list_documents(request)
}

#[tauri::command]
fn get_document(request: GetDocumentRequest) -> Result<Document, CoreError> {
    nexohub_core::commands::get_document(request)
}

#[tauri::command]
fn list_artifacts(request: ListArtifactsRequest) -> Result<Vec<Artifact>, CoreError> {
    nexohub_core::commands::list_artifacts(request)
}

#[tauri::command]
fn compress_pdf(request: CompressPdfRequest) -> Result<PdfToolResult, CoreError> {
    nexohub_core::commands::compress_pdf(request)
}

#[tauri::command]
fn organize_pdf(request: OrganizePdfRequest) -> Result<PdfToolResult, CoreError> {
    nexohub_core::commands::organize_pdf(request)
}

#[tauri::command]
fn create_text_revision(request: CreateTextRevisionRequest) -> Result<TextToolResult, CoreError> {
    nexohub_core::commands::create_text_revision(request)
}

#[tauri::command]
fn review_text(request: ReviewTextRequest) -> Result<ReviewTextResult, CoreError> {
    nexohub_core::language_tool::review_text(request)
}

#[tauri::command]
fn create_pdf_overlay(request: CreatePdfOverlayRequest) -> Result<Overlay, CoreError> {
    nexohub_core::commands::create_pdf_overlay(request)
}

#[tauri::command]
fn list_pdf_overlays(request: ListPdfOverlaysRequest) -> Result<Vec<Overlay>, CoreError> {
    nexohub_core::commands::list_pdf_overlays(request)
}

#[tauri::command]
fn create_anchor(request: CreateAnchorRequest) -> Result<Anchor, CoreError> {
    nexohub_core::commands::create_anchor(request)
}

#[tauri::command]
fn list_anchors(request: ListAnchorsRequest) -> Result<Vec<Anchor>, CoreError> {
    nexohub_core::commands::list_anchors(request)
}

#[tauri::command]
fn execute_ocr(
    request: nexohub_core::python_engine::ExecuteOcrRequest,
) -> Result<nexohub_core::python_engine::OcrToolResult, CoreError> {
    nexohub_core::commands::execute_ocr(request)
}

#[tauri::command]
fn inspect_docx(
    request: nexohub_core::python_engine::InspectDocxRequest,
) -> Result<nexohub_core::python_engine::DocxInspectionResult, CoreError> {
    nexohub_core::commands::inspect_docx(request)
}

#[tauri::command]
fn create_docx(
    request: nexohub_core::python_engine::CreateDocxRequest,
) -> Result<nexohub_core::python_engine::CreateDocxResult, CoreError> {
    nexohub_core::commands::create_docx(request)
}

#[tauri::command]
fn translate_text(
    request: nexohub_core::python_engine::TranslateTextRequest,
) -> Result<nexohub_core::python_engine::TranslateTextResult, CoreError> {
    nexohub_core::commands::translate_text(request)
}

#[tauri::command]
fn list_translation_models(
    request: nexohub_core::python_engine::ListTranslationModelsRequest,
) -> Result<nexohub_core::python_engine::ListTranslationModelsResult, CoreError> {
    nexohub_core::commands::list_translation_models(request)
}

#[tauri::command]
fn extract_information(
    request: nexohub_core::python_engine::ExtractInformationRequest,
) -> Result<nexohub_core::python_engine::ExtractInformationResult, CoreError> {
    nexohub_core::commands::extract_information(request)
}

#[tauri::command]
fn extract_pdf_images(
    request: nexohub_core::python_engine::ExtractPdfImagesRequest,
) -> Result<nexohub_core::python_engine::ExtractPdfImagesResult, CoreError> {
    nexohub_core::commands::extract_pdf_images(request)
}

#[tauri::command]
fn audit_project(
    request: nexohub_core::commands::AuditProjectRequest,
) -> Result<nexohub_core::domain::IntegrityAuditReport, CoreError> {
    nexohub_core::commands::audit_project(request)
}

#[tauri::command]
fn get_document_lineage(
    request: nexohub_core::commands::GetDocumentLineageRequest,
) -> Result<nexohub_core::domain::DocumentLineage, CoreError> {
    nexohub_core::commands::get_document_lineage(request)
}

#[tauri::command]
async fn convert_office_document(
    request: nexohub_core::office_engine::ConvertOfficeRequest,
) -> Result<nexohub_core::office_engine::ConvertOfficeResult, CoreError> {
    tauri::async_runtime::spawn_blocking(move || {
        nexohub_core::commands::convert_office_document(request)
    })
    .await
    .map_err(|_| {
        CoreError::new(
            nexohub_core::ErrorCode::PdfProcessing,
            "Falha interna ao aguardar a conversão Office.",
        )
    })?
}

#[tauri::command]
fn list_capabilities(
    request: nexohub_core::capabilities::ListCapabilitiesRequest,
) -> Result<nexohub_core::capabilities::ListCapabilitiesResult, CoreError> {
    nexohub_core::capabilities::list_capabilities(request)
}

#[tauri::command]
async fn install_capability(
    request: nexohub_core::capabilities::InstallCapabilityRequest,
) -> Result<nexohub_core::capabilities::InstallCapabilityResult, CoreError> {
    tauri::async_runtime::spawn_blocking(move || {
        nexohub_core::capabilities::install_capability(request)
    })
    .await
    .map_err(|_| {
        CoreError::new(
            nexohub_core::ErrorCode::CapabilityInstallationFailed,
            "Falha interna ao aguardar a instalação do recurso.",
        )
    })?
}

#[tauri::command]
fn cancel_capability_download(
    request: nexohub_core::capabilities::CancelCapabilityDownloadRequest,
) -> Result<nexohub_core::capabilities::CancelCapabilityDownloadResult, CoreError> {
    nexohub_core::capabilities::cancel_capability_download(request)
}

#[tauri::command]
fn uninstall_capability(
    request: nexohub_core::capabilities::UninstallCapabilityRequest,
) -> Result<nexohub_core::capabilities::UninstallCapabilityResult, CoreError> {
    nexohub_core::capabilities::uninstall_capability(request)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PickProjectFolderRequest {
    default_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PickProjectFolderResult {
    path: String,
    name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PickDocumentFileRequest {
    default_path: Option<String>,
    mime_types: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PickDocumentFileResult {
    path: String,
    name: String,
    mime_type: String,
}

fn is_unsafe_local_path_raw(trimmed: &str) -> bool {
    trimmed.is_empty()
        || trimmed.starts_with(r"\\")
        || trimmed.starts_with("//")
        || trimmed.contains("://")
        || trimmed.to_ascii_uppercase().starts_with(r"UNC\")
}

fn canonicalize_local_dir(path: &std::path::Path) -> Option<std::path::PathBuf> {
    if !path.is_dir() {
        return None;
    }
    let canonical = std::fs::canonicalize(path).ok()?;
    let raw_canonical = canonical.to_string_lossy();
    let normalized = raw_canonical
        .strip_prefix(r"\\?\")
        .unwrap_or(&raw_canonical);
    if normalized.starts_with(r"\\") || normalized.to_ascii_uppercase().starts_with(r"UNC\") {
        return None;
    }
    let clean_path = std::path::PathBuf::from(normalized);
    if clean_path.is_dir() {
        Some(clean_path)
    } else {
        None
    }
}

/// Restringe o diretório inicial do diálogo nativo a um caminho local já concedido,
/// impedindo resolução prévia de UNC/SMB ou device paths pelo shell do sistema.
fn safe_dialog_default_dir(raw: &str) -> Option<std::path::PathBuf> {
    let trimmed = raw.trim();
    if is_unsafe_local_path_raw(trimmed) {
        return None;
    }
    let path = std::path::Path::new(trimmed);
    if !nexohub_core::grant_broker::is_granted(path) {
        return None;
    }
    canonicalize_local_dir(path)
}

fn resolve_e2e_dialog_dir_from(raw: Option<&std::ffi::OsStr>) -> Option<std::path::PathBuf> {
    let raw_str = raw?.to_str()?.trim();
    if is_unsafe_local_path_raw(raw_str) {
        return None;
    }
    canonicalize_local_dir(std::path::Path::new(raw_str))
}

/// Resolve o diretório opt-in usado exclusivamente em testes E2E automatizados para
/// contornar diálogos modais nativos mantendo validação de caminho local e `grant_broker`.
fn resolve_e2e_dialog_dir() -> Option<std::path::PathBuf> {
    let raw = std::env::var_os("NEXOHUB_E2E_DIALOG_DIR");
    resolve_e2e_dialog_dir_from(raw.as_deref())
}

fn normalize_nexohub_project_path(path: &std::path::Path) -> std::path::PathBuf {
    let has_nexohub_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("nexohub"));
    if has_nexohub_ext {
        path.to_path_buf()
    } else {
        path.join("NexoHub.nexohub")
    }
}

fn grant_project_folder_result(
    target_project_dir: &std::path::Path,
) -> Result<PickProjectFolderResult, CoreError> {
    let granted = nexohub_core::grant_broker::grant_path(target_project_dir)?;
    let name = granted
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Projeto".to_string());
    Ok(PickProjectFolderResult {
        path: granted.to_string_lossy().to_string(),
        name,
    })
}

#[tauri::command]
async fn pick_project_folder(
    app: tauri::AppHandle,
    request: PickProjectFolderRequest,
) -> Result<Option<PickProjectFolderResult>, CoreError> {
    use tauri_plugin_dialog::DialogExt;
    if let Some(e2e_dir) = resolve_e2e_dialog_dir() {
        return Ok(Some(grant_project_folder_result(
            &e2e_dir.join("e2e-project.nexohub"),
        )?));
    }
    let mut builder = app.dialog().file();
    if let Some(ref default) = request.default_path
        && let Some(safe_dir) = safe_dialog_default_dir(default)
    {
        builder = builder.set_directory(safe_dir);
    }
    let folder = builder.blocking_pick_folder();
    if let Some(path) = folder {
        let path_buf = path.as_path().ok_or_else(|| {
            CoreError::new(
                nexohub_core::ErrorCode::InvalidArgument,
                "Caminho inválido.",
            )
        })?;
        // Concede somente a subpasta dedicada do projeto (.nexohub), nunca a pasta-pai inteira
        let target_project_dir = normalize_nexohub_project_path(path_buf);
        Ok(Some(grant_project_folder_result(&target_project_dir)?))
    } else {
        Ok(None)
    }
}

#[tauri::command]
async fn pick_document_file(
    app: tauri::AppHandle,
    request: PickDocumentFileRequest,
) -> Result<Option<PickDocumentFileResult>, CoreError> {
    use tauri_plugin_dialog::DialogExt;
    let mut builder = app.dialog().file();
    if let Some(ref default) = request.default_path
        && let Some(safe_dir) = safe_dialog_default_dir(default)
    {
        builder = builder.set_directory(safe_dir);
    }
    builder = builder.add_filter(
        "Documentos",
        &[
            "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt",
            "md", "html", "htm", "png", "jpg", "jpeg", "webp",
        ],
    );
    let file = builder.blocking_pick_file();
    if let Some(path) = file {
        let path_buf = path.as_path().ok_or_else(|| {
            CoreError::new(
                nexohub_core::ErrorCode::InvalidArgument,
                "Caminho inválido.",
            )
        })?;
        let granted = nexohub_core::grant_broker::grant_source_file(path_buf)?;
        let name = granted
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Documento".to_string());
        let ext = granted
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let mime_type = match ext.as_str() {
            "pdf" => "application/pdf",
            "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "doc" => "application/msword",
            "odt" => "application/vnd.oasis.opendocument.text",
            "rtf" => "application/rtf",
            "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "xls" => "application/vnd.ms-excel",
            "ods" => "application/vnd.oasis.opendocument.spreadsheet",
            "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "ppt" => "application/vnd.ms-powerpoint",
            "odp" => "application/vnd.oasis.opendocument.presentation",
            "txt" => "text/plain",
            "md" => "text/markdown",
            "html" | "htm" => "text/html",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            _ => "application/octet-stream",
        }
        .to_string();

        Ok(Some(PickDocumentFileResult {
            path: granted.to_string_lossy().to_string(),
            name,
            mime_type,
        }))
    } else {
        Ok(None)
    }
}

fn normalize_path(path: &std::path::Path) -> std::path::PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        let s = canonical.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return std::path::PathBuf::from(stripped);
        }
        canonical
    } else {
        path.to_path_buf()
    }
}

fn push_unique_dir(roots: &mut Vec<std::path::PathBuf>, candidate: std::path::PathBuf) {
    let normalized = normalize_path(&candidate);
    if !roots.contains(&normalized) {
        roots.push(normalized);
    }
}

fn collect_search_bases(app: &tauri::App) -> Vec<std::path::PathBuf> {
    let mut bases = Vec::new();
    if let Ok(local_data) = app.path().app_local_data_dir() {
        push_unique_dir(&mut bases, local_data);
    }
    if let Ok(resource_dir) = app.path().resolve("", BaseDirectory::Resource) {
        push_unique_dir(&mut bases, resource_dir);
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    if let Some(ref dir) = exe_dir {
        push_unique_dir(&mut bases, dir.clone());
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(5) {
            push_unique_dir(&mut bases, ancestor.to_path_buf());
        }
    }
    if let Some(ref dir) = exe_dir {
        for ancestor in dir.ancestors().take(6) {
            push_unique_dir(&mut bases, ancestor.to_path_buf());
        }
    }
    bases
}

fn has_lt_jar(dir: &std::path::Path) -> bool {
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

fn has_office_exe(dir: &std::path::Path) -> bool {
    dir.join("program").join("soffice.exe").is_file()
        || dir.join("program").join("soffice").is_file()
        || dir.join("soffice.exe").is_file()
        || dir.join("soffice").is_file()
}

fn auto_configure_local_runtimes(app: &tauri::App) {
    let bases = collect_search_bases(app);
    let mut runtime_candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Some(env_rt) = std::env::var_os("NEXOHUB_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
    {
        push_unique_dir(&mut runtime_candidates, env_rt);
    }
    if let Ok(res_rt) = app.path().resolve("runtime", BaseDirectory::Resource) {
        push_unique_dir(&mut runtime_candidates, res_rt);
    }
    for base in &bases {
        push_unique_dir(&mut runtime_candidates, base.join("runtime"));
    }

    // 0. Raiz de runtime unificada (preferindo diretório existente ou AppLocalData gravável)
    let resolved_runtime_root = runtime_candidates
        .iter()
        .find(|p| p.is_dir())
        .cloned()
        .or_else(|| {
            app.path()
                .resolve("runtime", BaseDirectory::AppLocalData)
                .ok()
        });
    if let Some(ref rt) = resolved_runtime_root {
        nexohub_core::capabilities::configure_runtime_root(rt.clone());
    }

    // 1. LanguageTool Community
    if let Some(lt_root) = runtime_candidates
        .iter()
        .map(|rt| rt.join("languagetool"))
        .find(|p| has_lt_jar(p))
        .or_else(|| {
            runtime_candidates
                .iter()
                .map(|rt| rt.join("languagetool"))
                .find(|p| p.is_dir())
        })
    {
        nexohub_core::language_tool::configure_installation_root(lt_root);
    }

    // 2. Modelos de Tradução (CTranslate2)
    let models_dir = runtime_candidates
        .iter()
        .map(|rt| rt.join("models"))
        .find(|p| p.join("opus-mt-tc-big-en-pt").join("model.bin").is_file())
        .or_else(|| {
            runtime_candidates
                .iter()
                .map(|rt| rt.join("models"))
                .find(|p| p.is_dir())
        })
        .or_else(|| resolved_runtime_root.as_ref().map(|rt| rt.join("models")));
    if let Some(dir) = models_dir {
        nexohub_core::capabilities::configure_models_dir(dir);
    }

    // 3. Executável Python e diretório src do sidecar
    let python_exe = bases.iter().find_map(|base| {
        [
            "runtime/python/Scripts/python.exe",
            "runtime/python/python.exe",
            "runtime/python/bin/python",
            "runtime/python/python",
            "engines/python/.venv/Scripts/python.exe",
            "engines/python/.venv/bin/python",
        ]
        .into_iter()
        .map(|rel| base.join(rel))
        .find(|p| p.is_file())
    });
    if let Some(exe) = python_exe {
        nexohub_core::python_engine::configure_python_executable(exe);
    }

    let python_src = bases.iter().find_map(|base| {
        [
            "runtime/python/src",
            "runtime/engines/python/src",
            "engines/python/src",
        ]
        .into_iter()
        .map(|rel| base.join(rel))
        .find(|p| p.join("nexohub_document_engine").is_dir())
    });
    if let Some(src) = python_src {
        nexohub_core::python_engine::configure_python_src_dir(src);
    }

    // 4. Runtime Office (LibreOffice portátil / Superpoder office.suite)
    if let Some(office_root) = runtime_candidates
        .iter()
        .map(|rt| rt.join("office"))
        .find(|p| has_office_exe(p))
    {
        nexohub_core::office_engine::configure_office_dir(office_root);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            auto_configure_local_runtimes(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cloud_account_request,
            cloud_identity_sign_in,
            cloud_identity_profile,
            cloud_identity_sign_out,
            create_project,
            open_project,
            import_document,
            import_document_bytes,
            read_artifact_bytes,
            save_launcher_output,
            record_launcher_result,
            list_documents,
            get_document,
            list_artifacts,
            compress_pdf,
            organize_pdf,
            create_text_revision,
            review_text,
            create_pdf_overlay,
            list_pdf_overlays,
            create_anchor,
            list_anchors,
            pick_project_folder,
            pick_document_file,
            execute_ocr,
            inspect_docx,
            create_docx,
            translate_text,
            list_translation_models,
            extract_information,
            extract_pdf_images,
            audit_project,
            get_document_lineage,
            convert_office_document,
            list_capabilities,
            install_capability,
            cancel_capability_download,
            uninstall_capability
        ])
        .run(tauri::generate_context!())
        .expect("não foi possível executar o shell desktop do NexoHub");
}

#[cfg(test)]
mod export_tests {
    use super::{
        grant_project_folder_result, normalize_nexohub_project_path, resolve_e2e_dialog_dir_from,
        validate_export_name, write_launcher_bytes,
    };
    use std::ffi::OsStr;

    #[test]
    fn accepts_supported_export_formats_without_path_components() {
        assert_eq!(validate_export_name("documento.pdf").unwrap(), "pdf");
        assert_eq!(validate_export_name("partes.zip").unwrap(), "zip");
        assert_eq!(validate_export_name("comparacao.diff.txt").unwrap(), "txt");
        for extension in [
            "png", "jpg", "jpeg", "webp", "md", "docx", "xlsx", "pptx", "csv", "json",
        ] {
            let name = format!("resultado.{extension}");
            assert_eq!(validate_export_name(&name).unwrap(), extension);
        }
        assert!(validate_export_name("../documento.pdf").is_err());
        assert!(validate_export_name("C:\\documento.pdf").is_err());
        assert!(validate_export_name("documento.exe").is_err());
    }

    #[test]
    fn resolves_only_existing_non_unc_local_e2e_dialog_dir() {
        assert!(resolve_e2e_dialog_dir_from(None).is_none());
        assert!(resolve_e2e_dialog_dir_from(Some(OsStr::new("   "))).is_none());
        assert!(
            resolve_e2e_dialog_dir_from(Some(OsStr::new(r"\\servidor\compartilhado"))).is_none()
        );
        assert!(
            resolve_e2e_dialog_dir_from(Some(OsStr::new("//servidor/compartilhado"))).is_none()
        );
        assert!(resolve_e2e_dialog_dir_from(Some(OsStr::new("file:///C:/temp"))).is_none());
        assert!(resolve_e2e_dialog_dir_from(Some(OsStr::new(r"UNC\servidor\pasta"))).is_none());

        let unique = format!(
            "nexohub-e2e-dialog-unit-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        assert!(resolve_e2e_dialog_dir_from(Some(root.as_os_str())).is_none());

        std::fs::create_dir_all(&root).unwrap();
        let file_path = root.join("arquivo.txt");
        std::fs::write(&file_path, b"conteudo").unwrap();
        assert!(resolve_e2e_dialog_dir_from(Some(file_path.as_os_str())).is_none());

        let resolved = resolve_e2e_dialog_dir_from(Some(root.as_os_str())).unwrap();
        assert!(resolved.is_dir());

        let project = grant_project_folder_result(&resolved.join("e2e-project.nexohub")).unwrap();
        assert_eq!(project.name, "e2e-project.nexohub");
        assert!(nexohub_core::grant_broker::is_granted(&project.path));

        let output_file = resolved.join("exportado.pdf");
        let granted_out = nexohub_core::grant_broker::grant_path(&output_file).unwrap();
        write_launcher_bytes(&granted_out, b"%PDF-1.7-v1").unwrap();
        write_launcher_bytes(&granted_out, b"%PDF-1.7-v2").unwrap();
        assert_eq!(std::fs::read(&granted_out).unwrap(), b"%PDF-1.7-v2");

        nexohub_core::grant_broker::revoke_path(&project.path);
        nexohub_core::grant_broker::revoke_path(&granted_out);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn normalizes_nexohub_project_path_case_insensitively() {
        assert_eq!(
            normalize_nexohub_project_path(std::path::Path::new("C:\\Projetos\\Caso.nexohub")),
            std::path::PathBuf::from("C:\\Projetos\\Caso.nexohub")
        );
        assert_eq!(
            normalize_nexohub_project_path(std::path::Path::new("C:\\Projetos\\Caso.NEXOHUB")),
            std::path::PathBuf::from("C:\\Projetos\\Caso.NEXOHUB")
        );
        assert_eq!(
            normalize_nexohub_project_path(std::path::Path::new("C:\\Projetos\\Caso.NexoHub")),
            std::path::PathBuf::from("C:\\Projetos\\Caso.NexoHub")
        );
        assert_eq!(
            normalize_nexohub_project_path(std::path::Path::new("C:\\Projetos\\Pasta")),
            std::path::PathBuf::from("C:\\Projetos\\Pasta").join("NexoHub.nexohub")
        );
    }
}
