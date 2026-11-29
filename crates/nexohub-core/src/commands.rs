//! Contratos estruturados para a porta IPC do desktop.

use crate::anchor_tools::{CreateAnchorRequest, ListAnchorsRequest};
use crate::domain::{Anchor, Overlay};
use crate::domain::{Artifact, Document, ImportedDocument, Project};
use crate::error::{CoreError, CoreResult, ErrorCode};
use crate::overlay_tools::{CreatePdfOverlayRequest, ListPdfOverlaysRequest};
use crate::pdf_tools::{CompressPdfRequest, OrganizePdfRequest, PdfToolResult};
use crate::storage::ProjectStore;
use crate::text_tools::{CreateTextRevisionRequest, TextToolResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectRequest {
    pub project_path: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenProjectRequest {
    pub project_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDocumentRequest {
    pub project_path: String,
    pub source_path: String,
    pub title: Option<String>,
    pub mime_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDocumentBytesRequest {
    pub project_path: String,
    pub title: String,
    pub mime_type: String,
    #[serde(default)]
    pub bytes: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_base64: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadArtifactBytesRequest {
    pub project_path: String,
    pub artifact_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordLauncherResultRequest {
    pub project_path: String,
    pub document_id: String,
    pub input_artifact_ids: Vec<String>,
    pub tool_id: String,
    pub mime_type: String,
    #[serde(default)]
    pub bytes: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_base64: Option<String>,
    pub parameters: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDocumentsRequest {
    pub project_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetDocumentRequest {
    pub project_path: String,
    pub document_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListArtifactsRequest {
    pub project_path: String,
    pub document_id: String,
}

pub fn create_project(request: CreateProjectRequest) -> CoreResult<Project> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::create(project_path, &request.name)?.project()
}

pub fn open_project(request: OpenProjectRequest) -> CoreResult<Project> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::open(project_path)?.project()
}

pub fn import_document(request: ImportDocumentRequest) -> CoreResult<ImportedDocument> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    let source_path = crate::grant_broker::require_granted_source_file(&request.source_path)?;
    ProjectStore::open(project_path)?.import_document(
        source_path,
        request.title.as_deref(),
        &request.mime_type,
    )
}

/// Decodifica Base64 RFC 4648 estrito validando o tamanho decodificado antes de alocar memória.
pub fn decode_base64_limited(encoded: &str, max_decoded_bytes: usize) -> CoreResult<Vec<u8>> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    if encoded.is_empty() {
        return Ok(Vec::new());
    }
    if !encoded.len().is_multiple_of(4) {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Conteúdo Base64 inválido (comprimento não múltiplo de 4).",
        ));
    }
    let padding = if encoded.ends_with("==") {
        2
    } else if encoded.ends_with('=') {
        1
    } else {
        0
    };
    let decoded_len = (encoded.len() / 4)
        .checked_mul(3)
        .and_then(|n| n.checked_sub(padding))
        .ok_or_else(|| {
            CoreError::new(
                ErrorCode::ResourceLimit,
                "O arquivo decodificado excede o limite permitido.",
            )
        })?;
    if decoded_len > max_decoded_bytes {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            format!(
                "O arquivo excede o limite de {} MiB.",
                max_decoded_bytes / (1024 * 1024)
            ),
        ));
    }
    let mut out = Vec::with_capacity(decoded_len);
    STANDARD
        .decode_vec(encoded, &mut out)
        .map_err(|_| CoreError::new(ErrorCode::InvalidArgument, "Conteúdo Base64 inválido."))?;
    if out.len() > max_decoded_bytes {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            format!(
                "O arquivo excede o limite de {} MiB.",
                max_decoded_bytes / (1024 * 1024)
            ),
        ));
    }
    Ok(out)
}

/// Resolve bytes enviados em vetor bruto ou em `bytesBase64`, aplicando o teto máximo permitido.
pub fn resolve_payload_bytes(
    bytes: Vec<u8>,
    bytes_base64: Option<String>,
    max_decoded_bytes: usize,
) -> CoreResult<Vec<u8>> {
    match bytes_base64 {
        Some(encoded) => {
            if !bytes.is_empty() {
                return Err(CoreError::new(
                    ErrorCode::InvalidArgument,
                    "Informe apenas bytes ou bytesBase64, nunca ambos.",
                ));
            }
            decode_base64_limited(&encoded, max_decoded_bytes)
        }
        None => {
            if bytes.len() > max_decoded_bytes {
                return Err(CoreError::new(
                    ErrorCode::ResourceLimit,
                    format!(
                        "O arquivo excede o limite de {} MiB.",
                        max_decoded_bytes / (1024 * 1024)
                    ),
                ));
            }
            Ok(bytes)
        }
    }
}

pub fn import_document_bytes(
    mut request: ImportDocumentBytesRequest,
) -> CoreResult<ImportedDocument> {
    let bytes = resolve_payload_bytes(
        std::mem::take(&mut request.bytes),
        request.bytes_base64.take(),
        256 * 1024 * 1024,
    )?;
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::open(project_path)?.import_document_bytes(
        &bytes,
        &request.title,
        &request.mime_type,
    )
}

pub fn read_artifact_bytes(request: ReadArtifactBytesRequest) -> CoreResult<Vec<u8>> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    let store = ProjectStore::open(project_path)?;
    if store.get_artifact(&request.artifact_id)?.size > 256 * 1024 * 1024 {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            "O artifact excede 256 MiB para download pela interface.",
        ));
    }
    store.read_artifact_bytes(&request.artifact_id)
}

pub fn record_launcher_result(
    mut request: RecordLauncherResultRequest,
) -> CoreResult<PdfToolResult> {
    request.bytes = resolve_payload_bytes(
        std::mem::take(&mut request.bytes),
        request.bytes_base64.take(),
        256 * 1024 * 1024,
    )?;
    if request.bytes.is_empty() || request.bytes.len() > 256 * 1024 * 1024 {
        return Err(CoreError::new(
            ErrorCode::ResourceLimit,
            "O resultado deve conter entre 1 byte e 256 MiB.",
        ));
    }
    let valid_type = match request.tool_id.as_str() {
        "pdf-merge" | "pdf-rotate" | "pdf-watermark" | "pdf-page-numbers" | "images-to-pdf" => {
            request.mime_type == "application/pdf"
        }
        "pdf-split" => matches!(
            request.mime_type.as_str(),
            "application/pdf" | "application/zip"
        ),
        "pdf-to-jpg" => matches!(request.mime_type.as_str(), "image/jpeg" | "application/zip"),
        "text-compare" | "text-translate" | "text-review" => request.mime_type == "text/plain",
        "pdf-ocr" => matches!(request.mime_type.as_str(), "application/pdf" | "text/plain"),
        _ => false,
    };
    if !valid_type {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Ferramenta ou tipo de resultado inválido.",
        ));
    }
    let valid_input_count = match request.tool_id.as_str() {
        "pdf-merge" => (2..=32).contains(&request.input_artifact_ids.len()),
        "images-to-pdf" => (1..=32).contains(&request.input_artifact_ids.len()),
        "pdf-split" | "pdf-rotate" | "pdf-watermark" | "pdf-page-numbers" | "pdf-to-jpg"
        | "pdf-ocr" | "text-translate" | "text-review" => request.input_artifact_ids.len() == 1,
        "text-compare" => request.input_artifact_ids.len() == 2,
        _ => false,
    };
    if !valid_input_count {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "A quantidade de artifacts de entrada não corresponde à ferramenta.",
        ));
    }
    let valid_content = match request.mime_type.as_str() {
        "application/pdf" => request.bytes.starts_with(b"%PDF-"),
        "application/zip" => request.bytes.starts_with(b"PK\x03\x04"),
        "text/plain" => std::str::from_utf8(&request.bytes).is_ok(),
        "image/jpeg" => request.bytes.starts_with(b"\xFF\xD8\xFF"),
        _ => false,
    };
    if !valid_content {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "O conteúdo do resultado não corresponde ao tipo declarado.",
        ));
    }
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    let mut store = ProjectStore::open(project_path)?;
    for id in &request.input_artifact_ids {
        let mime = &store.get_artifact(id)?.mime_type;
        let valid_input_mime = match request.tool_id.as_str() {
            "text-compare" => mime == "text/plain",
            "text-translate" | "text-review" => {
                mime == "text/plain"
                    || mime == "text/markdown"
                    || mime == "application/pdf"
                    || mime
                        == "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            "images-to-pdf" => mime.starts_with("image/"),
            "pdf-ocr" => mime == "application/pdf" || mime.starts_with("image/"),
            _ => mime == "application/pdf",
        };
        if !valid_input_mime {
            return Err(CoreError::new(
                ErrorCode::InvalidArgument,
                "O tipo de um artifact de entrada não corresponde à ferramenta.",
            ));
        }
    }
    let (artifact, operation) = store.create_derived_artifact_from_inputs(
        &request.document_id,
        &request.input_artifact_ids,
        &request.mime_type,
        &request.bytes,
        &request.tool_id,
        request.parameters,
    )?;
    Ok(PdfToolResult {
        artifact,
        operation,
    })
}

pub fn list_documents(request: ListDocumentsRequest) -> CoreResult<Vec<Document>> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::open(project_path)?.list_documents()
}

pub fn get_document(request: GetDocumentRequest) -> CoreResult<Document> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::open(project_path)?.get_document(&request.document_id)
}

pub fn list_artifacts(request: ListArtifactsRequest) -> CoreResult<Vec<Artifact>> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::open(project_path)?.list_artifacts(&request.document_id)
}

pub fn compress_pdf(request: CompressPdfRequest) -> CoreResult<PdfToolResult> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::pdf_tools::compress_pdf(request)
}

pub fn organize_pdf(request: OrganizePdfRequest) -> CoreResult<PdfToolResult> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::pdf_tools::organize_pdf(request)
}

pub fn create_text_revision(request: CreateTextRevisionRequest) -> CoreResult<TextToolResult> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::text_tools::create_text_revision(request)
}

pub fn create_pdf_overlay(request: CreatePdfOverlayRequest) -> CoreResult<Overlay> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::overlay_tools::create_pdf_overlay(request)
}

pub fn list_pdf_overlays(request: ListPdfOverlaysRequest) -> CoreResult<Vec<Overlay>> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::overlay_tools::list_pdf_overlays(request)
}

pub fn create_anchor(request: CreateAnchorRequest) -> CoreResult<Anchor> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::anchor_tools::create_anchor(request)
}

pub fn list_anchors(request: ListAnchorsRequest) -> CoreResult<Vec<Anchor>> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::anchor_tools::list_anchors(request)
}

pub fn execute_ocr(
    request: crate::python_engine::ExecuteOcrRequest,
) -> CoreResult<crate::python_engine::OcrToolResult> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::python_engine::execute_ocr(request)
}

pub fn inspect_docx(
    request: crate::python_engine::InspectDocxRequest,
) -> CoreResult<crate::python_engine::DocxInspectionResult> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::python_engine::inspect_docx(request)
}

pub fn create_docx(
    request: crate::python_engine::CreateDocxRequest,
) -> CoreResult<crate::python_engine::CreateDocxResult> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::python_engine::create_docx(request)
}

pub fn translate_text(
    request: crate::python_engine::TranslateTextRequest,
) -> CoreResult<crate::python_engine::TranslateTextResult> {
    if let Some(ref path) = request.project_path {
        let _ = crate::grant_broker::require_granted(path)?;
    }
    crate::python_engine::translate_text(request)
}

pub fn list_translation_models(
    request: crate::python_engine::ListTranslationModelsRequest,
) -> CoreResult<crate::python_engine::ListTranslationModelsResult> {
    if let Some(ref path) = request.project_path {
        let _ = crate::grant_broker::require_granted(path)?;
    }
    crate::python_engine::list_translation_models(request)
}

pub fn extract_information(
    request: crate::python_engine::ExtractInformationRequest,
) -> CoreResult<crate::python_engine::ExtractInformationResult> {
    if let Some(ref path) = request.project_path {
        let _ = crate::grant_broker::require_granted(path)?;
    }
    crate::python_engine::extract_information(request)
}

pub fn extract_pdf_images(
    request: crate::python_engine::ExtractPdfImagesRequest,
) -> CoreResult<crate::python_engine::ExtractPdfImagesResult> {
    let _ = crate::grant_broker::require_granted(&request.project_path)?;
    crate::python_engine::execute_extract_pdf_images(request)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditProjectRequest {
    pub project_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetDocumentLineageRequest {
    pub project_path: String,
    pub document_id: String,
}

pub fn audit_project(
    request: AuditProjectRequest,
) -> CoreResult<crate::domain::IntegrityAuditReport> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::open(project_path)?.audit_project_integrity()
}

pub fn get_document_lineage(
    request: GetDocumentLineageRequest,
) -> CoreResult<crate::domain::DocumentLineage> {
    let project_path = crate::grant_broker::require_granted(&request.project_path)?;
    ProjectStore::open(project_path)?.get_document_lineage(&request.document_id)
}

pub fn convert_office_document(
    request: crate::office_engine::ConvertOfficeRequest,
) -> CoreResult<crate::office_engine::ConvertOfficeResult> {
    if let Some(ref project_path) = request.project_path {
        let _ = crate::grant_broker::require_granted(project_path)?;
    }
    crate::office_engine::convert_office_bytes(&request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn records_text_review_and_translate_with_text_plain() {
        let temp_dir = std::env::temp_dir().join(format!("nexohub-cmd-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("diretório de teste deve ser criado");
        let project_path = temp_dir.join("Projeto.nexohub");
        crate::grant_broker::grant_path(&temp_dir).expect("caminho deve receber permissão");

        let mut store = ProjectStore::create(&project_path, "Texto").expect("projeto");
        let original = store
            .import_document_bytes(b"Texto original para revisao", "nota.txt", "text/plain")
            .expect("importação");
        drop(store);

        let review_res = record_launcher_result(RecordLauncherResultRequest {
            project_path: project_path.to_string_lossy().into_owned(),
            document_id: original.document.id.clone(),
            input_artifact_ids: vec![original.artifact.id.clone()],
            tool_id: "text-review".to_owned(),
            mime_type: "text/plain".to_owned(),
            bytes: b"Texto revisado".to_vec(),
            bytes_base64: None,
            parameters: json!({}),
        })
        .expect("text-review com text/plain e 1 entrada deve ser aceito");
        assert_eq!(review_res.artifact.mime_type, "text/plain");
        assert_eq!(review_res.operation.tool_id, "text-review");

        let translate_res = record_launcher_result(RecordLauncherResultRequest {
            project_path: project_path.to_string_lossy().into_owned(),
            document_id: original.document.id.clone(),
            input_artifact_ids: vec![original.artifact.id.clone()],
            tool_id: "text-translate".to_owned(),
            mime_type: "text/plain".to_owned(),
            bytes: b"Translated text".to_vec(),
            bytes_base64: None,
            parameters: json!({"sourceLang": "pt", "targetLang": "en"}),
        })
        .expect("text-translate com text/plain e 1 entrada deve ser aceito");
        assert_eq!(translate_res.artifact.mime_type, "text/plain");
        assert_eq!(translate_res.operation.tool_id, "text-translate");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn decode_base64_limited_validates_rfc4648_and_size_limit() {
        assert_eq!(decode_base64_limited("SGVsbG8=", 16).unwrap(), b"Hello");
        assert_eq!(decode_base64_limited("", 16).unwrap(), Vec::<u8>::new());

        // Whitespace, caracteres fora do alfabeto e padding inválido devem falhar com InvalidArgument
        for invalid in ["SGVs bG8=", "SGVs*G8=", "SGVsbG8", "====", "SG=sbG8="] {
            assert_eq!(
                decode_base64_limited(invalid, 64).unwrap_err().code,
                ErrorCode::InvalidArgument,
                "Entrada inválida aceita indevidamente: {invalid}"
            );
        }

        // Exceder o teto deve falhar com ResourceLimit sem alocar além do teto
        assert_eq!(
            decode_base64_limited("SGVsbG8=", 4).unwrap_err().code,
            ErrorCode::ResourceLimit
        );
        assert_eq!(decode_base64_limited("SGVsbG8=", 5).unwrap(), b"Hello");
    }
}
