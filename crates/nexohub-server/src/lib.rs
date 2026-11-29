pub mod cloud;
pub mod error;
mod sessions;

use axum::{
    Router,
    extract::{DefaultBodyLimit, Path as AxumPath, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::map_response,
    response::{IntoResponse, Json, Response},
    routing::{get, post},
};
use error::ApiError;
use nexohub_core::{
    CoreError, ErrorCode,
    capabilities::{ListCapabilitiesRequest, list_capabilities},
    commands::{
        CreateProjectRequest, GetDocumentRequest, ImportDocumentBytesRequest,
        ImportDocumentRequest, ListArtifactsRequest, ListDocumentsRequest, OpenProjectRequest,
        ReadArtifactBytesRequest, RecordLauncherResultRequest, compress_pdf, create_project,
        execute_ocr, extract_information, extract_pdf_images, get_document, import_document_bytes,
        inspect_docx, list_artifacts, list_documents, list_translation_models, open_project,
        organize_pdf, read_artifact_bytes, record_launcher_result, resolve_payload_bytes,
        translate_text,
    },
    language_tool::{ReviewTextRequest, review_text},
    office_engine::{ConvertOfficeRequest, ConvertOfficeResult, preflight_office_input},
    pdf_tools::{CompressPdfRequest, OrganizePdfRequest},
    python_engine::{
        CreateDocxRequest, ExecuteOcrRequest, ExtractInformationRequest, ExtractPdfImagesRequest,
        InspectDocxRequest, ListTranslationModelsRequest, TranslateTextRequest, create_docx,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sessions::{SESSION_HEADER, Sessions};
use std::path::PathBuf;
use std::sync::LazyLock;
use tokio::sync::Semaphore;

const MAX_HTTP_DOCUMENT_BYTES: usize = 50 * 1024 * 1024;
static HEAVY_OP_SEMAPHORE: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(4));

struct TempGrantGuard(Vec<PathBuf>);
impl Drop for TempGrantGuard {
    fn drop(&mut self) {
        for path in &self.0 {
            nexohub_core::grant_broker::revoke_path(path);
        }
    }
}

fn legacy_api_disabled() -> bool {
    std::env::var("NEXOHUB_DISABLE_LEGACY_API").as_deref() == Ok("true")
}
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

pub async fn health_handler() -> impl IntoResponse {
    Json(json!({
        "status": "healthy",
        "service": "nexohub-server",
        "version": env!("CARGO_PKG_VERSION"),
        "platform": "cloud-run"
    }))
}

/// Despacha tarefas bloqueantes de CPU e I/O para a threadpool do Tokio.
async fn run_blocking<F, T>(f: F) -> Result<T, ApiError>
where
    F: FnOnce() -> Result<T, CoreError> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| {
            CoreError::new(
                ErrorCode::StorageIo,
                format!("Falha de execução concorrente: {e}"),
            )
        })?
        .map_err(ApiError::from)
}

async fn invoke_handler(
    State(sessions): State<Sessions>,
    headers: HeaderMap,
    AxumPath(command): AxumPath<String>,
    Json(payload): Json<Value>,
) -> Result<Response, ApiError> {
    if legacy_api_disabled() {
        return Err(CoreError::new(
            ErrorCode::PermissionDenied,
            "API documental legada desativada neste ambiente.",
        )
        .into());
    }
    let payload = payload.get("request").cloned().unwrap_or(payload);
    if command == "pick_project_folder" {
        let (token, session) = run_blocking(move || sessions.allocate()).await?;
        let mut response = Json(json!({
            "path": session.project_path.to_string_lossy(),
            "name": "Sessão Web"
        }))
        .into_response();
        response.headers_mut().insert(
            SESSION_HEADER,
            HeaderValue::from_str(&token)
                .map_err(|_| CoreError::new(ErrorCode::StorageIo, "Falha ao alocar sessão."))?,
        );
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return Ok(response);
    }
    // Todos os comandos, inclusive os com contexto opcional, passam pela mesma barreira.
    let _session = if let Some(path) = payload.get("projectPath").filter(|path| !path.is_null()) {
        let path = path
            .as_str()
            .ok_or_else(|| {
                CoreError::new(ErrorCode::InvalidArgument, "Caminho do projeto inválido.")
            })?
            .to_owned();
        let token = headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or_else(|| {
                CoreError::new(ErrorCode::PermissionDenied, "Credencial de sessão ausente.")
            })?
            .to_owned();
        Some(run_blocking(move || sessions.authorize(&token, &path)).await?)
    } else {
        None
    };
    let _permit = if matches!(command.as_str(), "health" | "list_translation_models") {
        None
    } else {
        Some(HEAVY_OP_SEMAPHORE.try_acquire().map_err(|_| {
            CoreError::new(
                ErrorCode::ResourceLimit,
                "Servidor ocupado processando outras operações documentais.",
            )
        })?)
    };
    dispatch_command(command, payload)
        .await
        .map(IntoResponse::into_response)
}

async fn dispatch_command(command: String, payload: Value) -> Result<Json<Value>, ApiError> {
    match command.as_str() {
        "health" => Ok(Json(json!({ "status": "ok" }))),
        "create_project" => {
            let req: CreateProjectRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || create_project(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "open_project" => {
            let req: OpenProjectRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || open_project(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "import_document" => {
            // Bloqueio rigoroso de LFI conforme ADR-014 e ADR-015
            let _req: ImportDocumentRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            Err(CoreError::new(
                ErrorCode::PermissionDenied,
                "import_document por caminho do host não é permitido no servidor web. Utilize import_document_bytes.",
            ).into())
        }
        "import_document_bytes" => {
            let mut req: ImportDocumentBytesRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || {
                req.bytes = resolve_payload_bytes(
                    std::mem::take(&mut req.bytes),
                    req.bytes_base64.take(),
                    MAX_HTTP_DOCUMENT_BYTES,
                )?;
                import_document_bytes(req)
            })
            .await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "read_artifact_bytes" => {
            let req: ReadArtifactBytesRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || read_artifact_bytes(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "list_documents" => {
            let req: ListDocumentsRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || list_documents(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "get_document" => {
            let req: GetDocumentRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || get_document(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "list_artifacts" => {
            let req: ListArtifactsRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || list_artifacts(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "compress_pdf" => {
            let req: CompressPdfRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || compress_pdf(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "organize_pdf" => {
            let req: OrganizePdfRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || organize_pdf(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "record_launcher_result" => {
            let mut req: RecordLauncherResultRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || {
                req.bytes = resolve_payload_bytes(
                    std::mem::take(&mut req.bytes),
                    req.bytes_base64.take(),
                    MAX_HTTP_DOCUMENT_BYTES,
                )?;
                record_launcher_result(req)
            })
            .await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "execute_ocr" => {
            let req: ExecuteOcrRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || execute_ocr(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "inspect_docx" => {
            let req: InspectDocxRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || inspect_docx(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "create_docx" => {
            let req: CreateDocxRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || create_docx(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "translate_text" => {
            let req: TranslateTextRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || translate_text(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "list_translation_models" => {
            let req: ListTranslationModelsRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || list_translation_models(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "extract_information" => {
            let req: ExtractInformationRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || extract_information(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "extract_pdf_images" | "execute_extract_pdf_images" => {
            let req: ExtractPdfImagesRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || extract_pdf_images(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "list_capabilities" => {
            let req: ListCapabilitiesRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || list_capabilities(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "convert_office_document" => {
            let req: ConvertOfficeRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || {
                if req.bytes.len() > MAX_HTTP_DOCUMENT_BYTES {
                    return Err(CoreError::new(
                        ErrorCode::ResourceLimit,
                        "O arquivo excede o limite de 50 MiB do servidor web.",
                    ));
                }
                preflight_office_input(req.kind, &req.file_name, &req.bytes)?;
                Err::<ConvertOfficeResult, CoreError>(CoreError::new(
                    ErrorCode::CapabilityNotFound,
                    "A conversão Office no servidor Web requer o modo Nuvem Opcional habilitado (cloudEnabled=false).",
                ))
            })
            .await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        "review_text" => {
            let req: ReviewTextRequest = serde_json::from_value(payload)
                .map_err(|e| CoreError::new(ErrorCode::InvalidArgument, e.to_string()))?;
            let res = run_blocking(move || review_text(req)).await?;
            Ok(Json(serde_json::to_value(res).map_err(|e| {
                CoreError::new(ErrorCode::InvalidArgument, e.to_string())
            })?))
        }
        unknown => Err(CoreError::new(
            ErrorCode::InvalidArgument,
            format!("Comando desconhecido: {}", unknown),
        )
        .into()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatelessCompressPdfInput {
    pub bytes: Vec<u8>,
    pub compression_level: Option<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatelessCompressPdfOutput {
    pub bytes: Vec<u8>,
    pub original_size: usize,
    pub compressed_size: usize,
}

pub async fn stateless_compress_handler(
    Json(input): Json<StatelessCompressPdfInput>,
) -> Result<Json<StatelessCompressPdfOutput>, ApiError> {
    if legacy_api_disabled() {
        return Err(CoreError::new(
            ErrorCode::PermissionDenied,
            "API documental legada desativada neste ambiente.",
        )
        .into());
    }
    if input.bytes.is_empty() {
        return Err(
            CoreError::new(ErrorCode::InvalidArgument, "Bytes do PDF não informados.").into(),
        );
    }
    let _permit = HEAVY_OP_SEMAPHORE.try_acquire().map_err(|_| {
        CoreError::new(
            ErrorCode::ResourceLimit,
            "Servidor ocupado processando outras operações documentais.",
        )
    })?;

    run_blocking(move || {
        let temp_dir = tempfile::Builder::new()
            .prefix("nexohub-web-")
            .tempdir()
            .map_err(|_| {
                CoreError::new(ErrorCode::StorageIo, "Falha ao criar diretório temporário.")
            })?;
        let project_path = temp_dir.path().join("sessao.nexohub");
        let _grants = TempGrantGuard(vec![
            nexohub_core::grant_broker::grant_path(temp_dir.path())?,
            nexohub_core::grant_broker::grant_path(&project_path)?,
        ]);
        let project_str = project_path.to_string_lossy().to_string();

        create_project(CreateProjectRequest {
            project_path: project_str.clone(),
            name: "Sessao Web".to_string(),
        })?;

        let original_size = input.bytes.len();
        let imported = import_document_bytes(ImportDocumentBytesRequest {
            project_path: project_str.clone(),
            title: "documento.pdf".to_string(),
            mime_type: "application/pdf".to_string(),
            bytes: input.bytes,
            bytes_base64: None,
        })?;

        let res = compress_pdf(CompressPdfRequest {
            project_path: project_str.clone(),
            document_id: imported.document.id,
            artifact_id: imported.artifact.id,
            compression_level: input.compression_level.unwrap_or(6),
        })?;

        let out_bytes = read_artifact_bytes(ReadArtifactBytesRequest {
            project_path: project_str,
            artifact_id: res.artifact.id,
        })?;

        Ok(StatelessCompressPdfOutput {
            compressed_size: out_bytes.len(),
            original_size,
            bytes: out_bytes,
        })
    })
    .await
    .map(Json)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatelessOcrInput {
    pub bytes: Vec<u8>,
    pub title: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatelessOcrOutput {
    pub text: String,
    pub pages: usize,
    pub lines: Vec<nexohub_core::python_engine::OcrLineResult>,
}

pub async fn stateless_ocr_handler(
    Json(input): Json<StatelessOcrInput>,
) -> Result<Json<StatelessOcrOutput>, ApiError> {
    if legacy_api_disabled() {
        return Err(CoreError::new(
            ErrorCode::PermissionDenied,
            "API documental legada desativada neste ambiente.",
        )
        .into());
    }
    if input.bytes.is_empty() {
        return Err(CoreError::new(
            ErrorCode::InvalidArgument,
            "Bytes do documento não informados.",
        )
        .into());
    }
    let _permit = HEAVY_OP_SEMAPHORE.try_acquire().map_err(|_| {
        CoreError::new(
            ErrorCode::ResourceLimit,
            "Servidor ocupado processando outras operações documentais.",
        )
    })?;

    run_blocking(move || {
        let temp_dir = tempfile::Builder::new()
            .prefix("nexohub-ocr-")
            .tempdir()
            .map_err(|_| {
                CoreError::new(ErrorCode::StorageIo, "Falha ao criar diretório temporário.")
            })?;
        let project_path = temp_dir.path().join("sessao.nexohub");
        let _grants = TempGrantGuard(vec![
            nexohub_core::grant_broker::grant_path(temp_dir.path())?,
            nexohub_core::grant_broker::grant_path(&project_path)?,
        ]);
        let project_str = project_path.to_string_lossy().to_string();

        create_project(CreateProjectRequest {
            project_path: project_str.clone(),
            name: "Sessao OCR".to_string(),
        })?;

        let imported = import_document_bytes(ImportDocumentBytesRequest {
            project_path: project_str.clone(),
            title: input.title.unwrap_or_else(|| "documento".to_string()),
            mime_type: input
                .mime_type
                .unwrap_or_else(|| "application/pdf".to_string()),
            bytes: input.bytes,
            bytes_base64: None,
        })?;

        let res = execute_ocr(ExecuteOcrRequest {
            project_path: project_str,
            document_id: imported.document.id,
            artifact_id: imported.artifact.id,
        })?;

        Ok(StatelessOcrOutput {
            text: res.text,
            pages: res.pages,
            lines: res.lines,
        })
    })
    .await
    .map(Json)
}

/// Só respostas bem-sucedidas ganham cache longo; um 404 nunca é guardado por um ano.
async fn immutable_when_found(mut response: Response) -> Response {
    if response.status().is_success() {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }
    response
}

pub fn create_app(static_dir: Option<PathBuf>) -> Router {
    create_app_with_identity(static_dir, None)
}

pub fn create_app_with_identity(
    static_dir: Option<PathBuf>,
    identity: Option<std::sync::Arc<cloud::routes::CloudIdentityServices>>,
) -> Router {
    if let Some(services) = &identity {
        cloud::sweeper::spawn(services.clone());
    }
    let api_routes = Router::new()
        .route("/health", get(health_handler))
        .route("/invoke/{command}", post(invoke_handler))
        .with_state(Sessions::default())
        .route("/tools/compress_pdf", post(stateless_compress_handler))
        .route("/tools/ocr", post(stateless_ocr_handler));

    let app = Router::new()
        .nest("/api/v1", api_routes)
        .nest("/api/v1/cloud", cloud::routes::router(identity))
        .layer(DefaultBodyLimit::max(70 * 1024 * 1024))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any)
                .expose_headers([header::HeaderName::from_static(SESSION_HEADER)]),
        );

    if let Some(dir) = static_dir.filter(|d| d.exists()) {
        let index_file = dir.join("index.html");
        // Páginas e arquivos sem hash no nome: o navegador sempre revalida (304 se nada mudou),
        // para que um deploy novo nunca deixe uma página antiga apontando para arquivos removidos.
        let pages = Router::new()
            .fallback_service(ServeDir::new(&dir).fallback(ServeFile::new(index_file)))
            .layer(SetResponseHeaderLayer::if_not_present(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            ));
        // /assets/ tem o hash do conteúdo no nome. Arquivo ausente é 404, e não a página inicial,
        // para nunca guardar HTML como se fosse script.
        let assets = Router::new()
            .fallback_service(ServeDir::new(dir.join("assets")))
            .layer(map_response(immutable_when_found));
        let root = app.nest_service("/assets", assets).fallback_service(pages);
        // O balanceador público remove /hub; a URL da revisão acessa o mesmo prefixo diretamente.
        return Router::new().nest("/hub", root.clone()).merge(root);
    }

    app.fallback(|| async {
        (
            StatusCode::NOT_FOUND,
            "NexoHub Server: Rota não encontrada.",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::create_app;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    async fn post_invoke(
        app: &axum::Router,
        command: &str,
        payload: Value,
        token: Option<&str>,
    ) -> axum::response::Response {
        let mut req = Request::builder()
            .uri(format!("/api/v1/invoke/{command}"))
            .method("POST")
            .header("content-type", "application/json");
        if let Some(t) = token {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        app.clone()
            .oneshot(req.body(Body::from(payload.to_string())).unwrap())
            .await
            .unwrap()
    }

    fn encode_base64_for_test(data: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
        for chunk in data.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
            let triple = (b0 << 16) | (b1 << 8) | b2;
            out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[((triple >> 6) & 0x3F) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[(triple & 0x3F) as usize] as char
            } else {
                '='
            });
        }
        out
    }

    #[tokio::test]
    async fn invoke_list_capabilities_returns_ok() {
        let app = create_app(None);
        let res = post_invoke(&app, "list_capabilities", json!({}), None).await;
        assert_eq!(res.status(), StatusCode::OK);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert!(parsed["capabilities"].is_array());
        assert!(!parsed["capabilities"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn invoke_extract_pdf_images_routes_and_validates_payload() {
        let app = create_app(None);
        let res = post_invoke(&app, "extract_pdf_images", json!({}), None).await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(parsed["code"], "INVALID_ARGUMENT");
        assert!(
            !parsed["message"]
                .as_str()
                .unwrap_or_default()
                .contains("Comando desconhecido")
        );
    }

    #[tokio::test]
    async fn invoke_convert_office_document_returns_capability_not_found() {
        let app = create_app(None);
        let res = post_invoke(
            &app,
            "convert_office_document",
            json!({
                "kind": "word-to-pdf",
                "fileName": "documento.rtf",
                "bytes": b"{\\rtf1 teste}".to_vec()
            }),
            None,
        )
        .await;
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(parsed["code"], "CAPABILITY_NOT_FOUND");
    }

    #[tokio::test]
    async fn invoke_import_document_bytes_accepts_18mib_base64_and_rejects_over_50mib() {
        let app = create_app(None);
        let session_res = post_invoke(&app, "pick_project_folder", json!({}), None).await;
        assert_eq!(session_res.status(), StatusCode::OK);
        let token = session_res
            .headers()
            .get("x-nexohub-session")
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let session_body = session_res.into_body().collect().await.unwrap().to_bytes();
        let folder: Value = serde_json::from_slice(&session_body).unwrap();
        let project_path = folder["path"].as_str().unwrap().to_owned();

        let create_res = post_invoke(
            &app,
            "create_project",
            json!({ "projectPath": project_path, "name": "Projeto Base64" }),
            Some(&token),
        )
        .await;
        assert_eq!(create_res.status(), StatusCode::OK);

        let mut bytes_18mib = vec![b'A'; 18 * 1024 * 1024];
        bytes_18mib[..5].copy_from_slice(b"%PDF-");
        let b64_18mib = encode_base64_for_test(&bytes_18mib);
        let ok_res = post_invoke(
            &app,
            "import_document_bytes",
            json!({
                "projectPath": project_path,
                "title": "grande_18mib.pdf",
                "mimeType": "application/pdf",
                "bytesBase64": b64_18mib
            }),
            Some(&token),
        )
        .await;
        assert_eq!(ok_res.status(), StatusCode::OK);
        let ok_body = ok_res.into_body().collect().await.unwrap().to_bytes();
        let imported: Value = serde_json::from_slice(&ok_body).unwrap();
        assert_eq!(imported["artifact"]["size"], 18 * 1024 * 1024);

        let bytes_over_50mib = vec![b'B'; 50 * 1024 * 1024 + 1];
        let b64_over_50mib = encode_base64_for_test(&bytes_over_50mib);
        let too_large_res = post_invoke(
            &app,
            "import_document_bytes",
            json!({
                "projectPath": project_path,
                "title": "excede_50mib.bin",
                "mimeType": "application/octet-stream",
                "bytesBase64": b64_over_50mib
            }),
            Some(&token),
        )
        .await;
        assert_eq!(too_large_res.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let err_body = too_large_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes();
        let err_json: Value = serde_json::from_slice(&err_body).unwrap();
        assert_eq!(err_json["code"], "RESOURCE_LIMIT");

        let invalid_b64_res = post_invoke(
            &app,
            "import_document_bytes",
            json!({
                "projectPath": project_path,
                "title": "invalido.txt",
                "mimeType": "text/plain",
                "bytesBase64": "SGVs*G8="
            }),
            Some(&token),
        )
        .await;
        assert_eq!(invalid_b64_res.status(), StatusCode::BAD_REQUEST);
        let invalid_body = invalid_b64_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes();
        let invalid_json: Value = serde_json::from_slice(&invalid_body).unwrap();
        assert_eq!(invalid_json["code"], "INVALID_ARGUMENT");

        let record_res = post_invoke(
            &app,
            "record_launcher_result",
            json!({
                "projectPath": project_path,
                "documentId": imported["document"]["id"],
                "inputArtifactIds": [imported["artifact"]["id"]],
                "toolId": "pdf-rotate",
                "mimeType": "application/pdf",
                "bytesBase64": encode_base64_for_test(b"%PDF-1.7 rotated"),
                "parameters": { "degrees": 90 }
            }),
            Some(&token),
        )
        .await;
        assert_eq!(record_res.status(), StatusCode::OK);
    }
}
