# Correção E2E Profunda e Confiabilidade Total (v0.2.8) — Plano de Implementação

> **Para executores agênticos:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` (recomendado) ou `superpowers:executing-plans` para implementar este plano tarefa por tarefa. Passos usam caixas (`- [ ]`) para acompanhamento.

**Objetivo:** Eliminar todas as 25 falhas reproduzíveis (`F01`–`F25`) identificadas no diagnóstico E2E profundo do NexoHub nas superfícies Desktop Windows, Web Offline e Web Híbrida, elevando a confiabilidade operacional, a cobertura E2E real e a conformidade arquitetural.

**Arquitetura:** Preserva o monólito modular local-first (`apps/client`, `apps/desktop/src-tauri`, `crates/nexohub-core`, `crates/nexohub-server`, `packages/*`, `engines/python`). As correções organizam-se em 4 ondas sequenciais (`P0` a `P3`, 12 tarefas TDD), unificando contratos IPC/HTTP (`MIME`, `bytesBase64`, comandos), geometria OCR `2×`, descoberta de runtimes fora da raiz do repositório, execução real de capacidades/sidecars, exportação e navegação SPA unificadas, máquina de estados dos painéis, hardening concorrente/atômico em Rust e publicação do `ADR-022` adiando a UI `/studio`.

**Stack técnica:** TypeScript 7 (`strict`), React 19, Vite 8, Vitest, Playwright, Rust 2024 (Tauri v2, Axum, SQLite, `lopdf`), Python 3 (`uv`, `pytest`, RapidOCR, CTranslate2), LanguageTool `20261027` (Java 21), LibreOffice headless.

**Especificação:** [2026-11-27-correcao-e2e-confiabilidade-total-design.md](file:///c:/Users/Boni%20Jr/.antigravity-ide/NexoHub/docs/superpowers/specs/2026-11-27-correcao-e2e-confiabilidade-total-design.md)

## Restrições Globais

- Português brasileiro (`pt-BR`) via `translate()` em `apps/client/src/i18n/pt-BR.ts` para todo texto visível ao usuário ([AGENTS.md](file:///c:/Users/Boni%20Jr/.antigravity-ide/NexoHub/AGENTS.md) Regra 13).
- TypeScript permanece `strict`; zero `any` sem justificativa explícita ([AGENTS.md](file:///c:/Users/Boni%20Jr/.antigravity-ide/NexoHub/AGENTS.md) Regra 9).
- A UI nunca acessa filesystem, SQLite, shell ou sidecars diretamente; toda interação nativa passa por `DocumentCorePort` / Capability Ports e `grant_broker` ([AGENTS.md](file:///c:/Users/Boni%20Jr/.antigravity-ide/NexoHub/AGENTS.md) Regra 5, `ADR-014`).
- Originais importados são imutáveis; operações produzem novos artifacts derivados ([AGENTS.md](file:///c:/Users/Boni%20Jr/.antigravity-ide/NexoHub/AGENTS.md) Regra 4, `ADR-004`).
- `cloudEnabled=false` permanece obrigatório para motores documentais na Web; `BrowserDocumentCorePort` segue como adapter padrão sem upload silencioso (`ADR-001`, `ADR-020`).
- Snapshot do LanguageTool fixado em `20261027` (`SHA-256: 6c77a1b21ef2102eb7a7c47b6fa0d70b106ea1d63aef478e9fdedc730b57db0c`) e proibido incorporar `runtime/*` ao instalador Windows (`ADR-018`, `ADR-019`, `scripts/installer-policy.test.mjs`).
- **Proibição de commits automáticos:** Não executar `git commit`, PR, merge, release ou deploy sem solicitação explícita do usuário ([AGENTS.md](file:///c:/Users/Boni%20Jr/.antigravity-ide/NexoHub/AGENTS.md) Regra 12). Cada tarefa conclui com verificação de lint/typecheck/testes verdes.

## Foco de Revisão (Modos de Falha Críticos Cobertos nas Tarefas)

1. **Parâmetros e caixa mista em MIME (`"Text/Plain; charset=UTF-8"`, `"application/zip; name=out.zip"`) em `persistLauncherResult` (Tarefa 1):** normalização extrai apenas `type/subtype` em minúsculas antes de invocar `record_launcher_result`.
2. **Coordenadas OCR em escala `2×` próximas às bordas direita/inferior no `PdfEditorPanel` (Tarefa 2):** `line.bounds` (`[x0, y0, x1, y1]`) é convertido em `width = x1 - x0`, `height = y1 - y0` normalizado pelas dimensões reais do canvas OCR (`pageWidth`, `pageHeight`) com clamp `x + width <= 1` e `y + height <= 1`, impedindo `EDITOR_CAIXA`.
3. **Upload HTTP de PDF entre `16 MiB` e `49 MiB` no `nexohub-server` (Tarefa 4):** transporte `bytesBase64` passa com `HTTP 200` até `50 MiB` decodificados e rejeita arquivos `> 50 MiB` decodificados com erro estruturado (`ADR-015`).
4. **Inicialização Desktop fora da raiz do repositório em caminho com espaços (`C:\Temp\Pasta Com Espaco`) sem `.venv` local (Tarefa 5):** `list_capabilities` e `list_translation_models` não falham por `PYTHONPATH` relativo nem aceitam `python.exe` global sem `nexohub_document_engine`.
5. **Cancelamento do diálogo nativo "Salvar como" (`saveOutputFile` retornando `false`) nos 5 painéis exportadores (Tarefa 7):** encerra silenciosamente sem banner de erro e sem descartar o resultado já exibido em tela.

---

## Onda P0 — Bloqueadores Críticos de Confiabilidade

### Tarefa 1: Normalizar MIME e alinhar `toolId` em `persistLauncherResult` e `record_launcher_result` (`F01`, parte de `F22`)

**Arquivos:**
- Modificar: `apps/client/src/platform/tauri-document-core.ts:61-128`
- Modificar: `apps/client/src/platform/http-document-core.ts:202-260`
- Modificar: `crates/nexohub-core/src/commands.rs:138-170`
- Criar: `apps/client/src/platform/tauri-document-core.test.ts`

**Interfaces:**
- Consome `DocumentCorePort["persistLauncherResult"]` (`apps/client/src/platform/document-core.ts:23-39`).
- Produz `export function normalizeLauncherOutputMimeType(toolId: string, rawMimeType: string): "text/plain" | "application/zip" | "image/jpeg" | "application/pdf"` em `apps/client/src/platform/tauri-document-core.ts` (reutilizada por `http-document-core.ts`).

- [ ] **Step 1: Escrever testes falhando cobrindo MIME com `;charset=utf-8`, caixa mista e `text-translate`/`text-review`**

Em `apps/client/src/platform/tauri-document-core.test.ts`:
```ts
import { describe, expect, it, vi } from "vitest";
import { normalizeLauncherOutputMimeType, TauriDocumentCorePort } from "./tauri-document-core";

describe("normalizeLauncherOutputMimeType", () => {
  it("normaliza parâmetros charset e caixa mista para text/plain", () => {
    expect(normalizeLauncherOutputMimeType("pdf-ocr", "Text/Plain; charset=UTF-8")).toBe("text/plain");
    expect(normalizeLauncherOutputMimeType("pdf-split", "application/zip; name=out.zip")).toBe("application/zip");
  });
});
```
Adicionar também teste instanciando `TauriDocumentCorePort` com mock de `window.__TAURI_INTERNALS__.invoke` garantindo que `persistLauncherResult({ toolId: "pdf-ocr", files: [pdfFile], output: new Blob(["abc"], { type: "text/plain;charset=utf-8" }), parameters: {} })` e `toolId: "text-review"` invocam `record_launcher_result` com `mimeType: "text/plain"`.
Em `crates/nexohub-core/src/commands.rs` (`#[cfg(test)]`), adicionar `records_text_review_and_translate_with_text_plain` verificando aceitação de `tool_id: "text-review"` e `"text-translate"` com `mime_type: "text/plain"` e `input_artifact_ids.len() == 1`.

- [ ] **Step 2: Rodar testes para verificar falha inicial**

Run: `pnpm --filter @nexohub/client test -- tauri-document-core.test.ts && cargo test -p nexohub-core --locked records_text_review_and_translate_with_text_plain`
Expected: FAIL (`normalizeLauncherOutputMimeType` inexistente; `record_launcher_result` rejeita `"text-review"`/`"text-translate"`).

- [ ] **Step 3: Implementar normalização MIME e alinhar `toolId` entre TS e Rust**

1. Em `apps/client/src/platform/tauri-document-core.ts`: exportar `normalizeLauncherOutputMimeType(toolId, rawMimeType)` extraindo `rawMimeType.split(";")[0]?.trim().toLowerCase() ?? ""` (com retorno `"text/plain"` para `"text-compare" | "text-translate" | "text-review"` ou `"text/plain"`, `"application/zip"`, `"image/jpeg"`, fallback `"application/pdf"`); ampliar a união `toolId` de `persistLauncherResult` para incluir `"text-translate" | "text-review"`.
2. Em `apps/client/src/platform/http-document-core.ts`: reutilizar `normalizeLauncherOutputMimeType` e a mesma união `toolId`.
3. Em `crates/nexohub-core/src/commands.rs:138-164`: adicionar `"text-translate" | "text-review"` aos braços `valid_type` (`request.mime_type == "text/plain"`) e `valid_input_count` (`request.input_artifact_ids.len() == 1`).

- [ ] **Step 4: Validar testes passando e tipo estrito**

Run: `pnpm --filter @nexohub/client test -- tauri-document-core.test.ts && cargo test -p nexohub-core --locked commands::tests && pnpm check`
Expected: PASS (`0` erros).

---

### Tarefa 2: Corrigir conversão `[x0, y0, x1, y1]` em escala `2×`, `AbortSignal` e checagem de `commit()` no `PdfEditorPanel` (`F02`)

**Arquivos:**
- Modificar: `packages/contracts/src/index.ts` (`OcrLineResult`, adicionando campos opcionais `pageWidth?: number; pageHeight?: number;`)
- Modificar: `apps/client/src/platform/browser-ocr.ts:226-235`
- Modificar: `apps/client/src/features/launcher/PdfEditorPanel.tsx:218-261`
- Modificar: `apps/client/src/i18n/pt-BR.ts`
- Testar: `apps/client/src/features/launcher/PdfEditorPanel.test.tsx`

**Interfaces:**
- Consome `OcrLineResult` com `bounds: readonly [number, number, number, number]` (`[x0, y0, x1, y1]`) e `pageWidth?: number`, `pageHeight?: number`.
- Produz `export function mapOcrLineToEditorElement(line: OcrLineResult, pageIndex: number, logicalPageSize: { width: number; height: number }, id: string): EditorElement` em `PdfEditorPanel.tsx`.

- [ ] **Step 1: Escrever testes unitários falhando para geometria no quadrante inferior direito e falha de `commit()`**

Em `apps/client/src/features/launcher/PdfEditorPanel.test.tsx`, adicionar:
1. `mapOcrLineToEditorElement` recebendo `bounds: [480, 960, 1080, 1240]`, `pageWidth: 1190`, `pageHeight: 1684` (`2×` de `595×842`): deve produzir `x ≈ 0.403`, `y ≈ 0.570`, `width ≈ 0.504`, `height ≈ 0.166`, satisfazendo `x + width <= 1` e `y + height <= 1`, com `fontSize` compatível com escala lógica `1×` (`~112` clamped em `[8, 36]` → `36` apenas proporcional ao `1×`, não `2×`).
2. Teste de componente/execução de `runOcrForCurrentPage` com `commit` retornando `false` e com borda direita (`x0 = 1000, x1 = 1185, pageWidth = 1190`): quando `commit()` retorna `false`, `.pdf-editor-status` com `"Texto reconhecido via OCR e pronto para edição."` NÃO deve ser renderizado.

- [ ] **Step 2: Rodar testes para verificar falha atual**

Run: `pnpm --filter @nexohub/client test -- PdfEditorPanel.test.tsx`
Expected: FAIL (`mapOcrLineToEditorElement` não exportada e `status` verde exibido após `commit` retornar `false`).

- [ ] **Step 3: Implementar conversão `x1 - x0`, `y1 - y0`, `AbortSignal` e verificação de `commit()`**

1. Em `browser-ocr.ts:226-235`: incluir `pageWidth: canvas.width, pageHeight: canvas.height` em cada `lines.push(...)`.
2. Em `PdfEditorPanel.tsx`:
   - Implementar e exportar `mapOcrLineToEditorElement` calculando `rawW = Math.max(1, x1 - x0)`, `rawH = Math.max(1, y1 - y0)`, `baseW = Math.max(1, line.pageWidth ?? logicalPageSize.width)`, `baseH = Math.max(1, line.pageHeight ?? logicalPageSize.height)`, `x = clamp(x0 / baseW, 0.01, 0.95)`, `y = clamp(y0 / baseH, 0.01, 0.95)`, `width = clamp(rawW / baseW, 0.02, 1 - x)`, `height = clamp(rawH / baseH, 0.015, Math.min(0.25, 1 - y))` e `fontSize = clamp(Math.round((rawH / baseH) * logicalPageSize.height * 0.8), 8, 36)`.
   - Em `runOcrForCurrentPage`: usar `AbortController` armazenado em `useRef` (abortado ao desmontar ou trocar de `file`/`page`), passar `signal: controller.signal` para `performBrowserOcr`, verificar `const applied = await commit(commitEditorSnapshot(history, next));` e só chamar `setMode("select")` + `setStatus(translate("pdfEditor.ocrReadyStatus"))` quando `applied === true`.
   - Mover as strings de `runOcrForCurrentPage` para `apps/client/src/i18n/pt-BR.ts` usando `translate(...)`.

- [ ] **Step 4: Validar testes e checagem TypeScript**

Run: `pnpm --filter @nexohub/client test -- PdfEditorPanel.test.tsx && pnpm check`
Expected: PASS.

---

### Tarefa 3: Sincronizar `runtime/languagetool` para snapshot `20261027` e corrigir detecção de JAR aninhado (`F03`, parte de `F06`)

**Arquivos:**
- Modificar: `crates/nexohub-core/src/language_tool.rs:18-45` (expor `pub fn configured_installation_root() -> Option<PathBuf>`)
- Modificar: `crates/nexohub-core/src/capabilities.rs:120-126`
- Operação local de ambiente (fora de `git`): atualizar `runtime/languagetool` via `scripts/install-languagetool.ps1` para o snapshot `20261027` (`SHA-256: 6c77a1b21ef2102eb7a7c47b6fa0d70b106ea1d63aef478e9fdedc730b57db0c`).

**Interfaces:**
- Consome `language_tool::configured_installation_root() -> Option<PathBuf>`.
- Produz detecção consistente em `is_review_installed(root: &Path) -> bool` aceitando `dir/languagetool/languagetool-commandline.jar` e `dir/languagetool-commandline.jar`.

- [ ] **Step 1: Escrever teste falhando em `capabilities.rs` para layout aninhado `runtime/languagetool/languagetool/languagetool-commandline.jar`**

Em `crates/nexohub-core/src/capabilities.rs` (`#[cfg(test)]`), adicionar `detects_nested_and_flat_languagetool_jar_layout` criando pasta temporária com `<root>/languagetool/languagetool/languagetool-commandline.jar` e asserindo `assert!(is_review_installed(root))`.

- [ ] **Step 2: Rodar teste para confirmar falha atual**

Run: `cargo test -p nexohub-core --locked detects_nested_and_flat_languagetool_jar_layout`
Expected: FAIL (`is_review_installed` retorna `false` para o layout aninhado).

- [ ] **Step 3: Implementar `configured_installation_root()`, corrigir `is_review_installed` e sincronizar runtime local**

1. Em `crates/nexohub-core/src/language_tool.rs`: expor `pub fn configured_installation_root() -> Option<PathBuf>` retornando `INSTALLATION_ROOT.get().cloned()`.
2. Em `crates/nexohub-core/src/capabilities.rs:120-126`: consultar `NEXOHUB_LANGUAGETOOL_DIR`, `crate::language_tool::configured_installation_root()` e fallback `root.join("languagetool")`; verificar `has_lt_jar(dir)` testando `dir.join("languagetool-commandline.jar").is_file() || dir.join("languagetool").join("languagetool-commandline.jar").is_file() || dir.join("languagetool-server.jar").is_file() || dir.join("languagetool").join("languagetool-server.jar").is_file()`.
3. Reinstalar `runtime/languagetool` executando `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-languagetool.ps1 -InstallRoot runtime/languagetool` (verificando SHA-256 `6c77a1b2...`).

- [ ] **Step 4: Validar unit test e integração ignorada do LanguageTool**

Run: `cargo test -p nexohub-core --locked capabilities::tests && $env:NEXOHUB_LANGUAGETOOL_DIR = "$PWD\runtime\languagetool"; cargo test -p nexohub-core --locked -- --ignored --nocapture`
Expected: PASS (`6/6` nos testes ignorados do `nexohub-core`, incluindo `executes_installed_pt_br_snapshot`).

---

## Onda P1 — Paridade Web Híbrida, Runtimes Desktop, Capacidades e Exportação

### Tarefa 4: Alinhar `HttpDocumentCorePort` e `nexohub-server` aos ADRs 015, 016 e 020 com transporte `bytesBase64` (`F04`, `F05`)

**Arquivos:**
- Modificar: `packages/contracts/src/index.ts:71-145, 596-625`
- Modificar: `apps/client/src/platform/tool-availability.ts:34-43`
- Modificar: `apps/client/src/platform/http-document-core.ts:151-275`
- Modificar: `crates/nexohub-core/src/commands.rs` (`ImportDocumentBytesRequest`, `RecordLauncherResultRequest`, decoder Base64 com teto `50 MiB` em `nexohub-server`)
- Modificar: `crates/nexohub-server/src/lib.rs:151-313, 515-525`
- Criar/Modificar: `apps/client/src/platform/http-document-core.test.ts`, `apps/client/src/platform/tool-availability.test.ts`

**Interfaces:**
- Produz `export function buildHttpSupportedToolIds(options?: { cloudEnabled?: boolean }): ReadonlySet<string>` em `tool-availability.ts` (`httpSupportedToolIds` usa `cloudEnabled: false` por padrão).
- Estende `ImportDocumentBytesRequest` e `RecordLauncherResultRequest` para aceitar `{ bytesBase64?: string; bytes?: readonly number[] | Uint8Array }` no TS e `bytes_base64: Option<String>` + `#[serde(default)] bytes: Vec<u8>` no Rust.
- Expõe em `crates/nexohub-server/src/lib.rs::dispatch_command`: `"extract_pdf_images" | "execute_extract_pdf_images"`, `"list_capabilities"` e `"convert_office_document"` (via `run_blocking`).

- [ ] **Step 1: Escrever testes falhando para `tool-availability`, `bytesBase64` no `HttpDocumentCorePort` e endpoints do `nexohub-server`**

1. Em `apps/client/src/platform/tool-availability.test.ts`: asserir que `httpSupportedToolIds` NÃO contém `"word-to-pdf"`, `"excel-to-pdf"`, `"powerpoint-to-pdf"` quando `cloudEnabled` é `false` (38 ferramentas alinhadas aos executores reais), e passa a incluí-las quando `buildHttpSupportedToolIds({ cloudEnabled: true })` é chamado.
2. Em `apps/client/src/platform/http-document-core.test.ts`: verificar que `executePdfTool` e `persistLauncherResult` enviam `bytesBase64` (string Base64 sem `bytes: number[]`) para `import_document_bytes` e `record_launcher_result`.
3. Em `crates/nexohub-server/src/lib.rs` (`#[cfg(test)]`): adicionar testes `axum::Router` (`tower::ServiceExt::oneshot`) verificando `POST /api/v1/invoke/list_capabilities` -> `200`, `POST /api/v1/invoke/extract_pdf_images` (payload inválido sem sessão -> `400`/`401` em vez de `"Comando desconhecido"`), `POST /api/v1/invoke/convert_office_document` -> erro estruturado `CAPABILITY_NOT_FOUND` (não `"Comando desconhecido"`), e `import_document_bytes` aceitando `bytesBase64` de `18 MiB` (após `pick_project_folder`) e rejeitando `> 50 MiB` decodificados.

- [ ] **Step 2: Rodar testes para confirmar falha inicial**

Run: `pnpm --filter @nexohub/client test -- tool-availability.test.ts http-document-core.test.ts && cargo test -p nexohub-server --locked`
Expected: FAIL.

- [ ] **Step 3: Implementar alinhamento de catálogo, endpoints HTTP e transporte `bytesBase64`**

1. Em `apps/client/src/platform/tool-availability.ts`: implementar `buildHttpSupportedToolIds(options?: { cloudEnabled?: boolean })` excluindo `"desktop-superpower"` sempre e excluindo `"desktop-or-cloud"` quando `!options?.cloudEnabled`; definir `httpSupportedToolIds = buildHttpSupportedToolIds({ cloudEnabled: false })`.
2. Em `packages/contracts/src/index.ts`, `crates/nexohub-core/src/commands.rs` e `crates/nexohub-server/src/lib.rs`: adicionar `bytesBase64` / `bytes_base64` usando `base64` (já presente no `Cargo.lock` ou crate auditada já no workspace) com validação de tamanho decodificado `<= 50 MiB` no servidor antes de chamar `nexohub-core`; elevar `DefaultBodyLimit::max(70 * 1024 * 1024)` em `crates/nexohub-server/src/lib.rs:517`.
3. Em `apps/client/src/platform/http-document-core.ts`: criar helper `uint8ArrayToBase64(bytes: Uint8Array): string` em chunks de 32 KiB e enviar `bytesBase64` nas chamadas `import_document_bytes` e `record_launcher_result`.
4. Em `crates/nexohub-server/src/lib.rs::dispatch_command`: aceitar `"extract_pdf_images" | "execute_extract_pdf_images"`, adicionar `"list_capabilities"` e `"convert_office_document"` (despachados com `run_blocking`). *Nota:* manter `crates/nexohub-server` sem LibreOffice no `Dockerfile` enquanto `cloudEnabled=false`, retornando `CAPABILITY_NOT_FOUND` limpo conforme `ADR-016`/`ADR-020`.

- [ ] **Step 4: Validar testes TS e Rust**

Run: `pnpm --filter @nexohub/client test -- tool-availability.test.ts http-document-core.test.ts && cargo test -p nexohub-core -p nexohub-server --locked && pnpm check`
Expected: PASS.

---

### Tarefa 5: Unificar descoberta de runtimes Desktop fora da raiz do repo e integrar motores Python instalados (`F06`, `F08`)

**Arquivos:**
- Modificar: `crates/nexohub-core/src/capabilities.rs:92-147`
- Modificar: `crates/nexohub-core/src/python_engine.rs:255-355`
- Modificar: `engines/python/src/nexohub_document_engine/translation.py:230-235`
- Modificar: `apps/desktop/src-tauri/src/lib.rs:471-569`
- Modificar: `apps/client/src/platform/tauri-document-core.ts:15-25`
- Modificar: `apps/client/src/platform/launcher-tool-runner.ts:765-839, 940-975`
- Testar: `apps/client/src/platform/launcher-tool-runner.test.ts` (ou novo `ocr-translation-desktop.test.ts`)

**Interfaces:**
- Produz em `crates/nexohub-core/src/capabilities.rs`: `pub fn configure_runtime_root(path: PathBuf)`, `pub fn configure_models_dir(path: PathBuf)`.
- Produz em `crates/nexohub-core/src/python_engine.rs`: `pub fn configure_python_src_dir(path: PathBuf)` e resolução de `src` relativa ao `python_exe` / config sem depender de CWD.

- [ ] **Step 1: Escrever testes falhando em Rust (com `CWD = temp_dir`) e Vitest (motores nativos OCR `.txt` / Tradução)**

1. Em `crates/nexohub-core/src/python_engine.rs`: testar `resolve_python_src_dir(Some(Path::new("/app/engines/python/.venv/Scripts/python.exe")))` e testar que quando `python` do PATH não consegue importar `nexohub_document_engine` e não existe `src`, retorna `ErrorCode::ReviewUnavailable` (nunca erro genérico de processo `REVIEW_PROCESSING`).
2. Em `crates/nexohub-core/src/capabilities.rs`: testar `is_translation_installed` com `configure_models_dir` e `NEXOHUB_TRANSLATION_MODELS_DIR`.
3. Em Vitest (`apps/client/src/platform/tauri-document-core.test.ts` ou `launcher-tool-runner.test.ts`): testar que com `ocrEngine: "core"` + `ocrOutputMode: "text"`, `runLauncherTool` chama `execute_ocr` e persiste texto; com `ocrOutputMode: "searchable-pdf"`, não falha com `searchableFailed` mesmo quando `ocrEngine === "core"`.

- [ ] **Step 2: Rodar testes para confirmar falha inicial**

Run: `cargo test -p nexohub-core --locked python_engine::tests capabilities::tests && pnpm --filter @nexohub/client test -- tauri-document-core.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implementar resolução unificada de runtimes e acionamento seguro de sidecars Python**

1. Em `capabilities.rs`: adicionar `RUNTIME_ROOT_OVERRIDE: OnceLock<PathBuf>` e `MODELS_DIR_OVERRIDE: OnceLock<PathBuf>`; em `is_translation_installed` e `install_capability` aceitar `NEXOHUB_MODELS_DIR`, `NEXOHUB_TRANSLATION_MODELS_DIR` ou `MODELS_DIR_OVERRIDE`; em `is_ocr_installed` checar `python_engine::is_sidecar_available()`.
2. Em `engines/python/src/nexohub_document_engine/translation.py:230-234`: ler `os.environ.get("NEXOHUB_TRANSLATION_MODELS_DIR") or os.environ.get("NEXOHUB_MODELS_DIR")`.
3. Em `python_engine.rs`: derivar `src_dir` de `PYTHON_SRC_DIR`, `NEXOHUB_PYTHON_SRC_DIR`, ou ancestrais de `python_exe` (`python.exe -> Scripts -> .venv -> python -> src`); verificar existência de `src_dir` ou módulo antes de invocar Python do `PATH`.
4. Em `apps/desktop/src-tauri/src/lib.rs:auto_configure_local_runtimes`: resolver candidatos em `env::var_os(...)`, `BaseDirectory::AppLocalData`, `BaseDirectory::Resource`, `exe_dir/runtime` e ancestrais dev, chamando `capabilities::configure_runtime_root`, `capabilities::configure_models_dir`, `language_tool::configure_installation_root` e `python_engine::configure_python_*` (eliminando `unsafe { std::env::set_var }` onde substituído por `OnceLock`, mantendo apenas `NEXOHUB_TRANSLATION_MODELS_DIR` quando necessário ao processo filho Python via `command.env(...)` em `python_engine.rs`).
5. Em `tauri-document-core.ts` e `launcher-tool-runner.ts`: consultar `list_capabilities` (ou sinalizar `ocrEngine: "core"`, `translationEngine: "core"`); em `launcher-tool-runner.ts`, usar `execute_ocr` nativo quando `ocrOutputMode === "text"` (ou preencher `searchablePdfBytes` via `generateSearchablePdf` / fallback controlado quando `ocrOutputMode === "searchable-pdf"`), e usar `translate_text` para pares instalados (`en`→`pt`) com fallback explícito para `performBrowserTranslation` apenas quando o modelo nativo não estiver instalado.

- [ ] **Step 4: Validar testes Rust, Python e TS**

Run: `cargo test -p nexohub-core --locked && uv run --locked --project engines/python pytest && pnpm --filter @nexohub/client test -- tauri-document-core.test.ts`
Expected: PASS.

---

### Tarefa 6: Eliminar no-ops enganosos, extrair `office.suite` com segurança e implementar cancelamento real em `capabilities.rs` (`F07`)

**Arquivos:**
- Modificar: `crates/nexohub-core/src/office_engine.rs` (adicionar `pub(crate) fn extract_verified_zip_archive(archive_path: &Path, target_dir: &Path) -> CoreResult<()>`)
- Modificar: `crates/nexohub-core/src/capabilities.rs:340-545`

**Interfaces:**
- Consome `office_engine::extract_verified_zip_archive` com proteção anti-Zip-Bomb e traversal.
- Produz cancelamento cooperativo real via `ACTIVE_CAPABILITY_DOWNLOADS: LazyLock<Mutex<HashMap<String, Arc<AtomicBool>>>>` entre `download_file_with_sha256` e `cancel_capability_download`.

- [ ] **Step 1: Escrever testes falhando em `capabilities.rs` para extração ZIP de `office.suite`, cancelamento e recusa de no-op**

Em `crates/nexohub-core/src/capabilities.rs` (`#[cfg(test)]`):
1. `install_office_extracts_verified_zip_and_marks_installed`: cria ZIP sintético contendo `program/soffice.exe`, serve ou aponta via servidor HTTP local efêmero (`127.0.0.1:0` com `NEXOHUB_OFFICE_DOWNLOAD_URL` + SHA-256), executa `install_capability("office.suite")` e confirma `office.download.zip` removido, `office/program/soffice.exe` extraído e `is_office_installed(&root) == true`.
2. `rejects_noop_install_when_runtime_absent`: chama `install_capability("ocr.vision")`, `"text.deep_review"` e `"pdf.super_compress"` em raiz vazia e confirma `Err(CapabilityInstallationFailed)`.
3. `cancel_capability_download_aborts_active_flag`: registra token ativo, chama `cancel_capability_download` e confirma transição imediata da flag atômica para `true` e remoção de arquivo parcial.

- [ ] **Step 2: Rodar testes para confirmar falha inicial**

Run: `cargo test -p nexohub-core --locked capabilities::tests`
Expected: FAIL (`ocr.vision`/`text.deep_review` retornam `Ok(success: true)` e `office.suite` não extrai o ZIP).

- [ ] **Step 3: Implementar extração validada, cancelamento por token e verificação real de capacidades**

1. Em `office_engine.rs`: extrair helper `pub(crate) fn extract_verified_zip_archive(archive_path: &Path, target_dir: &Path) -> CoreResult<()>` validando entradas (`<= MAX_ZIP_ENTRIES`, razão `<= MAX_ZIP_EXPANSION_RATIO`, total descomprimido `<= MAX_ZIP_UNCOMPRESSED_BYTES`, rejeitando `..` e symlinks).
2. Em `capabilities.rs`:
   - `install_capability("office.suite")` baixa para arquivo temporário, valida SHA-256, extrai via `extract_verified_zip_archive` para staging, move atomicamente para `office_dir`, remove o `.zip` e valida `is_office_installed(&root)`.
   - `download_file_with_sha256` recebe `cancel_flag: &AtomicBool`, checa `cancel_flag.load(Ordering::Acquire)` a cada chunk lido, remove arquivo parcial e retorna `ErrorCode::InvalidArgument` ou código cancelado dedicado se abortado.
   - `"ocr.vision" | "text.deep_review" | "pdf.super_compress"`: checar `is_*_installed(&root)`; se ausente, retornar `Err(CoreError::new(ErrorCode::CapabilityInstallationFailed, ...))` (removendo falso `success: true`).

- [ ] **Step 4: Validar testes Rust e Clippy**

Run: `cargo test -p nexohub-core --locked capabilities::tests office_engine::tests && cargo clippy -p nexohub-core --all-targets --locked -- -D warnings`
Expected: PASS.

---

### Tarefa 7: Migrar os 5 painéis com `<a download>` para `saveOutputFile` e corrigir atalhos SPA `#/...` (`F09`, `F10`)

**Arquivos:**
- Criar: `apps/client/src/platform/save-output.ts`
- Criar: `apps/client/src/platform/save-output.test.ts`
- Modificar: `apps/client/src/features/launcher/PdfSummarizePanel.tsx:35-80, 200-235`
- Modificar: `apps/client/src/features/launcher/ReviewDocumentPanel.tsx:17-70`
- Modificar: `apps/client/src/features/launcher/TranslateDocumentPanel.tsx:7-75`
- Modificar: `apps/client/src/features/launcher/PdfToMarkdownPanel.tsx:15-50, 245-270`
- Modificar: `apps/client/src/features/launcher/OcrScannerPanel.tsx:15-45, 70-85`
- Modificar: `apps/client/src/features/launcher/DedicatedToolView.tsx:1486-1495, 2468-2615, 2824-2860`
- Modificar: `apps/client/src/features/launcher/dedicated/renderSecurityFormPanel.tsx:129-158`
- Modificar: `apps/client/src/App.tsx` e `apps/client/src/i18n/pt-BR.ts`
- Testar: `apps/client/src/features/launcher/PdfSummarizePanel.test.tsx`, `apps/client/src/features/launcher/ReviewWorkflow.test.tsx`, `apps/client/src/features/launcher/TranslationWorkflow.test.tsx`

**Interfaces:**
- Produz `export async function saveOrDownloadBlob(saveOutputFile: ((req: { blob: Blob; fileName: string }) => Promise<boolean>) | undefined, blob: Blob, fileName: string): Promise<boolean>` em `apps/client/src/platform/save-output.ts`.
- Todos os 5 painéis passam a aceitar `onSaveOutput?: (blob: Blob, fileName: string) => Promise<boolean>`.
- `renderSecurityFormPanel` recebe `onNavigateToTool: (toolId: "pdf-sign" | "pdf-compress" | "pdf-organize") => void`.

- [ ] **Step 1: Escrever testes falhando para `saveOrDownloadBlob`, cancelamento silencioso no `PdfSummarizePanel` e atalhos SPA**

1. Em `apps/client/src/platform/save-output.test.ts`: validar que quando `saveOutputFile` existe, ele é invocado e nenhum `<a download>` é inserido no DOM; quando `saveOutputFile` retorna `false` (usuário cancelou), resolve `false` sem lançar erro.
2. Em `PdfSummarizePanel.test.tsx`: validar que `handleExportPdf`, `handleExportMarkdown` e `handleExportTxt` chamam `onSaveOutput`; quando `onSaveOutput` retorna `false`, nenhum erro aparece e o resumo permanece em tela; quando `buildSummaryPdfBytes` ou `onSaveOutput` lança erro, exibe alerta traduzido via `try/catch`.
3. Em `ReviewWorkflow.test.tsx` / teste de `renderSecurityFormPanel`: clicar em `"Abrir Assinar PDF"`, `"Comprimir PDF"` e `"Organizar PDF"` chama `onNavigateToTool("pdf-sign" | "pdf-compress" | "pdf-organize")` e **nunca** altera `window.location.hash`.

- [ ] **Step 2: Rodar testes para confirmar falha inicial**

Run: `pnpm --filter @nexohub/client test -- save-output.test.ts PdfSummarizePanel.test.tsx`
Expected: FAIL.

- [ ] **Step 3: Implementar `saveOrDownloadBlob`, plugar os 5 painéis e substituir `window.location.hash`**

1. Criar `apps/client/src/platform/save-output.ts` encapsulando `if (saveOutputFile) return saveOutputFile({ blob, fileName });` com fallback `<a download>` exclusivo de navegador puro.
2. Atualizar `PdfSummarizePanel`, `ReviewDocumentPanel`, `TranslateDocumentPanel`, `PdfToMarkdownPanel` e `OcrScannerPanel` para delegar ao callback `onSaveOutput` (e em `DedicatedToolView.tsx`, injetar `onSaveOutput={(blob, fileName) => saveOrDownloadBlob(documentCore.saveOutputFile?.bind(documentCore), blob, fileName)}`).
3. Em `PdfSummarizePanel.handleExportPdf`, envolver em `try/catch` com estado de erro local exibido em `[role="alert"]` usando chave de `pt-BR.ts`.
4. Em `renderSecurityFormPanel.tsx:129-155`, trocar os 3 `window.location.hash = "#/..."` por `p.onOpenToolById?.("pdf-sign" | "pdf-compress" | "pdf-organize")` ligado em `DedicatedToolView` / `App.tsx` ao roteador por `pathname` (`history.pushState`).

- [ ] **Step 4: Validar testes e checagem TypeScript**

Run: `pnpm --filter @nexohub/client test -- save-output.test.ts PdfSummarizePanel.test.tsx ReviewWorkflow.test.tsx TranslationWorkflow.test.tsx && pnpm check`
Expected: PASS.

---

## Onda P2 — Motor HTML→PDF, CI Desktop, Integridade de Estado da UI e Hardening Rust

### Tarefa 8: Corrigir espaçamento na camada de texto de `HTML para PDF` e destravar `windows-pages-e2e.spec.ts` (`F12`, `F13`)

**Arquivos:**
- Modificar: `apps/client/src/platform/html-to-pdf-converter.ts:820-847`
- Modificar: `apps/desktop/src-tauri/src/lib.rs:90-125, 354-393`
- Modificar: `apps/client/e2e/windows-pages-e2e.spec.ts:1-80, 465-545`
- Testar: `apps/client/src/platform/html-to-pdf-converter.test.ts`

**Interfaces:**
- Em `apps/desktop/src-tauri/src/lib.rs`: suporte estritamente opt-in a `NEXOHUB_E2E_DIALOG_DIR` dentro de `pick_project_folder` e `save_launcher_output`, sempre passando pelo `grant_broker` e restringindo destino ao diretório autorizado.

- [ ] **Step 1: Escrever teste falhando em `html-to-pdf-converter.test.ts` extraindo texto via `pdfjs-dist`**

Adicionar teste em `html-to-pdf-converter.test.ts` que cria página com texto `"Titulo de teste"` e `"Conteudo de exemplo"` (incluindo linha com múltiplas palavras em `boxWidth` largo) via função que gera a camada invisível, lê o PDF resultante com `pdfjs-dist` `getTextContent()` e assere `expect(extracted).toContain("Conteudo de exemplo")` e `expect(extracted).not.toContain("Conteudo   de")` (espaço simples exato).

- [ ] **Step 2: Rodar teste para confirmar falha atual**

Run: `pnpm --filter @nexohub/client test -- html-to-pdf-converter.test.ts`
Expected: FAIL (espaçamento esticado detectado na extração PDF.js).

- [ ] **Step 3: Corrigir `setTextMatrix` na camada invisível, adicionar `NEXOHUB_E2E_DIALOG_DIR` e atualizar seletores ARIA**

1. Em `html-to-pdf-converter.ts:820-847`: calcular `fontSize` para ajustar largura natural próxima a `boxWidth` ou emitir palavras separadas em `x` calculado com espaçamento real de palavra (`scaleX` limitado a `[0.85, 1.15]`) e `pdfY` alinhado, evitando que `setTextMatrix(scaleX, ...)` distorça a métrica de glifos de espaço no PDF.js.
2. Em `apps/desktop/src-tauri/src/lib.rs`: criar helper `resolve_e2e_dialog_dir() -> Option<PathBuf>` lendo `env::var_os("NEXOHUB_E2E_DIALOG_DIR")` (apenas se existir e for diretório local não-UNC); em `pick_project_folder`, retornar `grant_path(&dir.join("e2e-project.nexohub"))`; em `save_launcher_output`, sanitizar `Path::new(&request.file_name).file_name()` e gravar em `dir.join(file_name)` via `grant_broker` + `write_atomic`.
3. Em `apps/client/e2e/windows-pages-e2e.spec.ts`: configurar `NEXOHUB_E2E_DIALOG_DIR` em pasta temporária isolada no `env` do `nexohub-desktop.exe` e corrigir `L494` (`PDF para Word`) e `L527` (`Extrair Imagens`) de `getByRole("link")` para `getByRole("button")`.

- [ ] **Step 4: Validar teste unitário e suíte Desktop E2E completa**

Run: `pnpm --filter @nexohub/client test -- html-to-pdf-converter.test.ts && pnpm --filter @nexohub/client build:desktop`
Expected: PASS (e após rebuild release de `nexohub-desktop.exe`, `windows-pages-e2e.spec.ts` executa sem bloqueios de diálogo nativo).

---

### Tarefa 9: Corrigir máquina de estados nos painéis (`text-review`, `pdf-summarize`, `pdf-split`, `text-compare`, `pdf-unlock`, `DedicatedToolView` e `popstate`) (`F14`–`F21`)

**Arquivos:**
- Modificar: `apps/client/src/features/launcher/DedicatedToolView.tsx:754-772, 1024-1035, 1214-1260, 1486-1495, 1680-1690, 1850-1860, 1918-1935`
- Modificar: `apps/client/src/features/launcher/SplitPdfPanel.tsx:79-150`
- Modificar: `apps/client/src/features/launcher/DocumentComparePanel.tsx:208-236, 450-480`
- Modificar: `apps/client/src/features/launcher/dedicated/renderSecurityFormPanel.tsx:136-158`
- Modificar: `apps/client/src/platform/launcher-tool-runner.ts:890-912`
- Modificar: `apps/client/src/platform/pdf-summarizer.ts`
- Modificar: `apps/client/src/App.tsx:240-292`
- Testar: `ReviewWorkflow.test.tsx`, `SplitPdfPanel.test.tsx`, `DocumentComparePanel.test.tsx`, `UnlockPdfPanel.test.tsx`, `PdfSummarizePanel.test.tsx`, `App.test.tsx`

- [ ] **Step 1: Escrever testes falhando cobrindo cada um dos 8 bugs de estado (`F14`–`F21`)**

1. `ReviewWorkflow.test.tsx`: aplicar correções em `"Eu fasso isso hoje."` → `"Eu faço isso hoje."`, clicar `"Revisar Texto"` novamente e asserir que a 2ª chamada recebe `"Eu faço isso hoje."` (não o texto original); testar também que `CoreError` genérico no `review_text` vira `ToolRunError("EXECUTION_FAILED", ...)` amigável.
2. `PdfSummarizePanel.test.tsx` / `DedicatedToolView`: simular 1º resumo bem-sucedido seguido de 2ª execução com erro e asserir que `result` passa a `null` e não vaza mensagem técnica bruta.
3. `SplitPdfPanel.test.tsx`: passar `pageThumbnails={{ 1: "data:1", 2: "data:2", 3: "data:3", 4: "data:4" }}` com intervalo `[2, 3]` e verificar `src` distintos; digitar `start = 4` com `end = 2` e verificar ajuste para `end >= start` sem intervalo invertido.
4. `DocumentComparePanel.test.tsx`: verificar `accept` contendo `.docx`, race condition com leitura lenta seguida de rápida mantendo a última, e remoção de arquivo limpando `doc1Text`/`doc2Text`/`doc3Text`/`showDoc3`.
5. `UnlockPdfPanel.test.tsx`: verificar renderização de `.unlock-error-banner` quando `DedicatedToolView` está em `status === "error"`.
6. `DedicatedToolView` + `App.test.tsx`: (a) após concluir `pdf-repair` (`shouldStayInWorkspace`), trocar de zona NÃO chama `window.confirm`; (b) em `popstate` após `GlobalDropzone` + navegação, `initialFilesForTool` é limpo e não vaza arquivo para a rota anterior; (c) `pdf-extract-pages` renderiza grade completa e `totalOriginalBytes === 0` não produz `NaN`.

- [ ] **Step 2: Rodar testes para confirmar falhas**

Run: `pnpm --filter @nexohub/client test -- ReviewWorkflow.test.tsx SplitPdfPanel.test.tsx DocumentComparePanel.test.tsx UnlockPdfPanel.test.tsx PdfSummarizePanel.test.tsx App.test.tsx`
Expected: FAIL nas novas asserções.

- [ ] **Step 3: Aplicar as 8 correções de estado em UI e runner**

1. `DedicatedToolView.tsx:1683` (`F14`): para `tool.id === "text-review"`, usar `reviewedText || (inputTab === "text" ? directText : doc1Text)`. Em `launcher-tool-runner.ts:908-910`, encapsular erro não-indisponibilidade em `new ToolRunError("EXECUTION_FAILED", translate("dedicated.errorProcessing"))`.
2. `DedicatedToolView.tsx:1486-1494` (`F15`): limpar `setPdfSummaryResult(null)` ao iniciar `summarizeRun`; em `pdf-summarizer.ts`, nunca concatenar `error.message` técnico à mensagem traduzida.
3. `DedicatedToolView.tsx:1024-1028, 1855-1857` + `SplitPdfPanel.tsx:79-150` (`F16`, `F21`): usar `"pdf-split"` em `isGridTool` (`L1026` já tinha `"pdf-extract-pages"`, remover `"pdf-extract"`); guardar `totalOriginalBytes > 0 ? ... : 0`; em `SplitPdfPanel.tsx`, exibir `pageThumbnails?.[interval.start]` / `pageThumbnails?.[interval.end]` e ajustar `end = Math.max(clamped, item.end)` / `start = Math.min(clamped, item.start)` em `handleUpdateInterval`.
4. `DocumentComparePanel.tsx` (`F17`): adicionar `.docx` ao `accept`, usar contador sequencial por slot para ignorar leituras obsoletas, e resetar texto/estado ao remover arquivo.
5. `renderSecurityFormPanel.tsx:138-156` (`F18`): passar `errorMessage={p.status === "error" ? (p.errorMessage ?? undefined) : undefined}` para `<UnlockPdfPanel>`.
6. `DedicatedToolView.tsx:758-771, 1918-1934` (`F19`): criar `const [completedStayInWorkspace, setCompletedStayInWorkspace] = useState(false)` (setado em `true` junto de `shouldStayInWorkspace`, resetado ao editar arquivos/texto/opções) e pular `registerToolNavigationGuard` quando `completedStayInWorkspace` for `true`.
7. `App.tsx:258` (`F20`): chamar `setInitialFilesForTool([])` dentro de `handlePopState` antes de resolver a nova rota.

- [ ] **Step 4: Rodar suíte do client e `pnpm check`**

Run: `pnpm --filter @nexohub/client test && pnpm check`
Expected: PASS (`0` erros).

---

### Tarefa 10: Hardening concorrente/atômico no Rust (`office_engine`, `cloud_identity`, `save_launcher_output`) e navegação SPA da Conta Cloud (`F22`, `F23`)

**Arquivos:**
- Modificar: `crates/nexohub-core/src/office_engine.rs:47-68, 425-492`
- Modificar: `crates/nexohub-core/src/cloud_identity.rs:430-445`
- Modificar: `apps/desktop/src-tauri/src/cloud_identity.rs:58-82`
- Modificar: `apps/desktop/src-tauri/src/lib.rs:105-125`
- Modificar: `apps/client/src/platform/app-paths.ts`
- Modificar: `apps/client/src/main.tsx`
- Modificar: `apps/client/src/features/cloud/CloudAccountControl.tsx`
- Modificar: `apps/client/src/features/cloud/CloudAccountPage.tsx`
- Modificar: `apps/client/src/features/cloud/CloudLoginPage.tsx:45-130`
- Testar: `crates/nexohub-core/src/office_engine.rs`, `apps/client/src/features/cloud/CloudLoginPage.test.tsx`

- [ ] **Step 1: Escrever testes falhando em Rust (drenagem `stderr` > 64 KiB + escrita atômica) e Vitest (`emailLink` + SPA navigation)**

1. Em `crates/nexohub-core/src/office_engine.rs`: teste `drains_large_stderr_without_blocking` simulando leitura limitada concorrente `read_bounded_stderr` sobre pipe com `128 KiB` sem travar.
2. Em `apps/client/src/features/cloud/CloudLoginPage.test.tsx`: simular `complete === true` com `binding` Desktop (`state` na URL) e `rememberedEmail` preenchido, asserindo que `account.completeDesktop(binding)` é chamado em vez de parar em `account.emailSent`; testar também que cliques nos links internos disparam `navigateToAppPath` sem `window.location.assign` quando SPA ativo.

- [ ] **Step 2: Rodar testes para confirmar falha inicial**

Run: `cargo test -p nexohub-core --locked office_engine::tests && pnpm --filter @nexohub/client test -- CloudLoginPage.test.tsx`
Expected: FAIL.

- [ ] **Step 3: Implementar hardening Rust e navegação SPA unificada**

1. `office_engine.rs`: usar `crate::sidecar::SensitiveTempDir`; após `spawn()`, drenar `child.stderr.take()` em `std::thread::spawn` com teto de `8192` bytes e fazer `.join()` após `try_wait()` terminar; validar codificação `%20` em `user_installation_file_url`.
2. `crates/nexohub-core/src/cloud_identity.rs` e `apps/desktop/src-tauri/src/lib.rs`: usar `nexohub_core::atomic_file::write_atomic` em `SessionVault::save` e `save_launcher_output`.
3. `apps/desktop/src-tauri/src/cloud_identity.rs:load_or_refresh_token`: copiar `(session, generation)` sob `VAULT_LOCK`, soltar o `MutexGuard` antes de `refresh_session(&session)`, readquirir `VAULT_LOCK` e salvar somente se `GENERATION.load(Ordering::Acquire) == generation`.
4. `app-paths.ts` + `main.tsx` + `Cloud*`: adicionar `navigateToAppPath(path)` (despachando `PopStateEvent` via `history.pushState` sem full-reload), montar `<CloudAccountPage />`, `<CloudLoginPage />` e `<App />` sob um componente roteador raiz reativo em `main.tsx` (preservando `TauriDocumentCorePort` / `projectPath` em memória), interceptar cliques sem modificadores nos links `/conta`, `/cloud/login` e `/pdf`, e corrigir `if (!complete && ...)` em `CloudLoginPage.tsx:50` garantindo execução de `completeDesktop(binding)` quando `complete === true`.

- [ ] **Step 4: Validar testes Rust e TS**

Run: `cargo test -p nexohub-core --locked && cargo clippy --workspace --all-targets --locked -- -D warnings && pnpm --filter @nexohub/client test -- CloudLoginPage.test.tsx`
Expected: PASS.

---

## Onda P3 — `ADR-022` (`Studio`), Governança `i18n` (`Regra 13`) e Higiene Final

### Tarefa 11: Publicar `ADR-022` adiando a UI `/studio`, alinhar `ARCHITECTURE.md` e limpar código/CSS órfão (`F11`)

**Arquivos:**
- Criar: `docs/adr/ADR-022-adiamento-superficie-studio.md`
- Modificar: `docs/ARCHITECTURE.md:10-22, 97-116`
- Modificar: `apps/client/src/App.tsx:277-292`
- Remover: `apps/client/src/features/launcher/OpenStudioCTA.tsx`, `apps/client/src/features/launcher/RecentProjects.tsx`, `apps/client/src/styles/studio.css` (e eventuais testes exclusivos desses 3 arquivos órfãos, preservando integralmente `packages/domain` e `packages/tool-sdk`)
- Testar: `apps/client/src/App.test.tsx`

- [ ] **Step 1: Escrever teste falhando em `App.test.tsx` para rota `/studio`**

Testar que abrir a aplicação com `window.location.pathname = "/studio"` chama `history.replaceState` normalizando a URL para `"/pdf"` (ou `/hub/pdf` com `BASE_URL`) e renderiza o Hub sem referências a componentes do Studio.

- [ ] **Step 2: Rodar teste para confirmar falha atual**

Run: `pnpm --filter @nexohub/client test -- App.test.tsx`
Expected: FAIL (URL permanece `/studio` sem `replaceState` para `/pdf`).

- [ ] **Step 3: Publicar `ADR-022`, atualizar `ARCHITECTURE.md`, redirecionar `/studio` e limpar órfãos**

1. Criar `docs/adr/ADR-022-adiamento-superficie-studio.md` formalizando que a superfície visual `Studio` (`Nexo Layers` / `NexoFlow`) permanece adiada fora da vitrine ativa (mantendo os contratos e motor puro testados em `packages/domain` e `packages/tool-sdk/src/recipe-runner.ts` para fase futura).
2. Atualizar `docs/ARCHITECTURE.md` marcando `Studio` como futuro/adiado conforme `ADR-022`.
3. Em `apps/client/src/App.tsx`: quando rota não corresponder a `/`, `/pdf`, `/img`, nem `ROUTE_TOOL_MAP`, normalizar para `withAppBase("/pdf")` via `window.history.replaceState`.
4. Remover `OpenStudioCTA.tsx`, `RecentProjects.tsx`, `styles/studio.css` após confirmar por `rg` zero importações em uso produtivo.

- [ ] **Step 4: Validar testes e build**

Run: `pnpm --filter @nexohub/client test -- App.test.tsx && pnpm check && pnpm --filter @nexohub/client build:web`
Expected: PASS.

---

### Tarefa 12: Centralizar strings `pt-BR` em `i18n/pt-BR.ts` (Regra 13), configurar `standardFontDataUrl` e fechar higiene (`F24`, `F25`)

**Arquivos:**
- Criar: `apps/client/src/platform/pdfjs-fonts.ts` (`export function getPdfjsStandardFontDataUrl(): string | undefined`)
- Criar: `apps/client/src/i18n/i18n-compliance.test.ts`
- Modificar: `apps/client/src/i18n/pt-BR.ts`
- Modificar: `apps/client/src/platform/{pdf-engine.ts,browser-ocr.ts,excel-converter.ts,markdown-converter.ts,pdf-comparison.ts,pdf-to-word-converter.ts,pdfa-converter.ts}` (usar `getPdfjsStandardFontDataUrl()`)
- Modificar: painéis TSX e módulos `platform/` com strings `pt-BR` hardcoded (incluindo `PdfPageGridPanel.tsx`, `HtmlToPdfPanel.tsx`, `SplitPdfPanel.tsx`, `UseCapabilities`/`CapabilitiesModal`, `DocumentComparePanel.tsx`, `office-client.ts`, `launcher-tool-runner.ts`, etc.)
- Modificar: `apps/client/src/features/launcher/HtmlToPdfPanel.tsx` (rejeitar upload `0 B` e tratar `FileReader.onerror`)
- Modificar: `apps/client/src/features/launcher/ScanToPdfPanel.tsx` (`e.target.value = ""` após seleção)
- Modificar: `apps/client/src/platform/browser-document-core.ts` (chave única `crypto.randomUUID()` em `registerUploadedFile` + hash SHA-256 real em `create_text_revision`)
- Modificar: `apps/desktop/src-tauri/src/lib.rs:375, 407-410` (`.nexohub` case-insensitive via `eq_ignore_ascii_case` e filtro de `pick_document_file` incluindo `.doc`, `.docx`, `.xls`, `.xlsx`, `.ppt`, `.pptx`, `.odt`, `.ods`, `.odp`, `.webp`, `.html`, `.htm`)
- Modificar: `pnpm-workspace.yaml:21`, `docs/PRODUCT.md:10`, `docs/CATALOGO-FERRAMENTAS.md:5`

- [ ] **Step 1: Escrever testes falhando para `i18n`, `standardFontDataUrl` em ambiente `test`, upload `0 B` em `HtmlToPdfPanel` e colisão de nomes no `BrowserDocumentCorePort`**

1. Em `apps/client/src/i18n/i18n-compliance.test.ts`: verificar ausência de avisos `standardFontDataUrl` ao invocar `getPdfjsStandardFontDataUrl()` em Vitest e validar consistência das chaves adicionadas em `pt-BR.ts`.
2. Em `apps/client/src/platform/browser-document-core.test.ts`: registrar dois `File` com mesmo nome `"doc.pdf"` e conteúdos distintos e asserir `path` diferentes sem sobrescrever o primeiro; testar `create_text_revision` retornando hash SHA-256 hexadecimal de 64 caracteres válido.
3. Em `HtmlToPdfPanel.test.tsx`: carregar `new File([], "vazio.html", { type: "text/html" })` e asserir mensagem de erro i18n sem habilitar execução com arquivo vazio.

- [ ] **Step 2: Rodar testes para confirmar falha inicial**

Run: `pnpm --filter @nexohub/client test -- i18n-compliance.test.ts browser-document-core.test.ts`
Expected: FAIL.

- [ ] **Step 3: Migrar literais para `pt-BR.ts`, unificar `standardFontDataUrl` e aplicar itens de higiene**

1. Criar `apps/client/src/platform/pdfjs-fonts.ts`: em ambiente Node/Vitest (`NODE_ENV === "test"` ou sem `window.location.origin`), retornar caminho `file://.../public/standard_fonts/` resolvido se acessível ou `undefined` sem disparar alerta de URL inválida; em browser, retornar `new URL(withAppBase("standard_fonts/"), window.location.origin).href`. Adotar nos 7 arquivos `pdfjs-dist`.
2. Migrar todas as strings `pt-BR` visíveis dos TSX de `features/` e mensagens de erro de `platform/` para chaves semânticas em `apps/client/src/i18n/pt-BR.ts`.
3. Corrigir `HtmlToPdfPanel.tsx` (`file.size === 0` e `reader.onerror`), `ScanToPdfPanel.tsx` (`e.target.value = ""`), `browser-document-core.ts` (`crypto.randomUUID()` + `computeSha256Hex`), `apps/desktop/src-tauri/src/lib.rs:375,407-410` (`.nexohub` case-insensitive e extensões Office/WebP/HTML), `pnpm-workspace.yaml:21` e versão nos docs (`PRODUCT.md`, `CATALOGO-FERRAMENTAS.md`).

- [ ] **Step 4: Executar bateria completa final de verificação (Regra 11 do `AGENTS.md`)**

Run:
```powershell
pnpm check && pnpm test && pnpm quality:check && pnpm release:verify && pnpm licenses:check && uv run --locked --project engines/python ruff check engines/python && uv run --locked --project engines/python pytest && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked && pnpm test:e2e
```
Expected: Todos com `exit code 0`, zero warnings `standardFontDataUrl`, zero erros Biome/TS/Clippy/Ruff.

---

## Matriz de Rastreabilidade Completa (`F01`–`F25` → Tarefas 1–12)

| Falha | Sev. | Tarefa | Validação Objetiva |
|---|---|---|---|
| **F01** | Crítica | Tarefa 1 | `tauri-document-core.test.ts` + `commands::tests` (`"text/plain;charset=utf-8"` → `"text/plain"`) |
| **F02** | Crítica | Tarefa 2 | `PdfEditorPanel.test.tsx` (escala `2×`, quadrante inferior direito sem `EDITOR_CAIXA`, `commit()` `false`) |
| **F03** | Alta | Tarefa 3 | `cargo test -p nexohub-core --locked -- --ignored executes_installed_pt_br_snapshot` |
| **F04** | Alta | Tarefa 4 | `tool-availability.test.ts` + testes `nexohub-server` (`list_capabilities`, `extract_pdf_images`, `convert_office_document`) |
| **F05** | Alta | Tarefa 4 | `http-document-core.test.ts` + `nexohub-server` upload `bytesBase64` até `50 MiB` |
| **F06** | Alta | Tarefas 3, 5 | `capabilities::tests` + `python_engine::tests` com `CWD = temp_dir` |
| **F07** | Alta | Tarefa 6 | `capabilities::tests` (extração ZIP `office.suite`, cancelamento e rejeição de no-ops) |
| **F08** | Alta | Tarefa 5 | `launcher-tool-runner` usando sidecar Python em OCR `.txt` e tradução nativa |
| **F09** | Alta | Tarefa 7 | Navegação SPA sem `window.location.hash` em `renderSecurityFormPanel` |
| **F10** | Alta | Tarefa 7 | `save-output.test.ts` + 5 painéis usando `saveOrDownloadBlob` |
| **F11** | Alta | Tarefa 11 | `ADR-022`, `ARCHITECTURE.md`, `App.test.tsx` (`/studio` → `/pdf`) e remoção de órfãos |
| **F12** | Média | Tarefa 8 | `html-to-pdf-converter.test.ts` (`"Conteudo de exemplo"` sem espaço triplo) |
| **F13** | Média | Tarefa 8 | `windows-pages-e2e.spec.ts` com `NEXOHUB_E2E_DIALOG_DIR` e seletores `button` |
| **F14** | Média | Tarefa 9 | `ReviewWorkflow.test.tsx` (re-revisão usa `reviewedText`; `CoreError` encapsulado) |
| **F15** | Média | Tarefa 9 | `PdfSummarizePanel.test.tsx` (`result` limpo na 2ª execução e sem erro técnico bruto) |
| **F16** | Média | Tarefa 9 | `SplitPdfPanel.test.tsx` (miniaturas por página e bloqueio `start > end`) |
| **F17** | Média | Tarefa 9 | `DocumentComparePanel.test.tsx` (`.docx`, race token, limpeza ao remover) |
| **F18** | Média | Tarefa 9 | `UnlockPdfPanel.test.tsx` (`.unlock-error-banner` visível em erro) |
| **F19** | Média | Tarefa 9 | `DedicatedToolView` (`completedStayInWorkspace` evita `confirm` pós-conclusão) |
| **F20** | Média | Tarefa 9 | `App.test.tsx` (`popstate` limpa `initialFilesForTool`) |
| **F21** | Média | Tarefa 9 | `DedicatedToolView` (`"pdf-split"` em `isGridTool`, guarda `totalOriginalBytes > 0`) |
| **F22** | Média | Tarefas 1, 10 | `CloudLoginPage.test.tsx` + SPA navigation sem reload + 11 ferramentas no Rust |
| **F23** | Média | Tarefa 10 | `office_engine::tests` (`stderr` concorrente, `SensitiveTempDir`, `write_atomic`, `VAULT_LOCK`) |
| **F24** | Média | Tarefa 12 | `i18n-compliance.test.ts` + zero strings hardcoded e zero warnings `standardFontDataUrl` |
| **F25** | Baixa | Tarefa 12 | `browser-document-core.test.ts`, `HtmlToPdfPanel` `0 B`, `ScanToPdfPanel`, filtro Tauri, `pnpm-workspace.yaml` e docs |
