# Especificação de Design — Correção E2E Profunda e Confiabilidade Total (v0.2.8)

- **Data:** 27/11/2026
- **Linha de base auditada:** `0.2.7` / `main` (`92a8d23`)
- **Fonte diagnóstica:** Diagnóstico E2E profundo executado em Web Offline, Web Híbrida (`nexohub-server`) e Desktop Windows (`nexohub-desktop.exe` + sidecars Python/Java/LibreOffice), com 25 falhas reproduzíveis (`F01`–`F25`: 2 Críticas, 9 Altas, 13 Médias, 1 Baixa).
- **Decisões relacionadas:** [ADR-001](../../adr/ADR-001-local-first.md), [ADR-004](../../adr/ADR-004-immutable-originals.md), [ADR-008](../../adr/ADR-008-license-policy.md), [ADR-009](../../adr/ADR-009-idioma-e-internacionalizacao.md), [ADR-010](../../adr/ADR-010-windows-first.md), [ADR-014](../../adr/ADR-014-broker-de-grants-de-caminho.md), [ADR-015](../../adr/ADR-015-backend-remoto-cloud-run.md), [ADR-016](../../adr/ADR-016-motor-documentos-office.md), [ADR-018](../../adr/ADR-018-atualizacao-languagetool-20261027.md), [ADR-019](../../adr/ADR-019-distribuicao-runtime-languagetool.md), [ADR-020](../../adr/ADR-020-nuvem-opcional-cotas.md).

---

## 1. Intenção e Motivação

Embora todas as 16 verificações padrão da linha de base (`pnpm check`, `pnpm test` [1.099 testes], `cargo clippy`, `cargo test` [164 testes], `pytest` [45] e `pnpm test:e2e` [407 em `/`, 314 em `/hub/`]) passem com `exit code 0`, a execução E2E ao vivo revelou que o aplicativo falha nas fronteiras reais de integração:

1. Contratos divergentes entre `apps/client`, `apps/desktop/src-tauri`, `crates/nexohub-core` e `crates/nexohub-server` (normalização de MIME, nomes de comandos HTTP, expansão 3,57× de `Vec<u8>` em JSON, ausência de `bytesBase64` e ferramentas de nuvem anunciadas com `cloudEnabled=false`).
2. Descoberta frágil de runtimes e sidecars quando `nexohub-desktop.exe` executa fora da raiz do repositório (`PYTHONPATH` relativo, divergência `NEXOHUB_MODELS_DIR` vs `NEXOHUB_TRANSLATION_MODELS_DIR`, caminho de `languagetool-commandline.jar` em `capabilities.rs:124`, snapshot local de LanguageTool fora do hash do `ADR-018` e flags `"browser"` travadas no `TauriDocumentCorePort`).
3. Bugs de estado e matemática na UI (coordenadas `[x0, y0, x1, y1]` 2× tratadas como `[x, y, w, h]` 1× no `PdfEditorPanel` com falso positivo após falha de `commit()`, links `#/...`, 5 painéis exportando via `<a download>`, perda de revisão em `text-review`, resumo antigo retido em `pdf-summarize`, miniaturas fixas/intervalo invertido em `pdf-split`, omissão de `.docx` e race em `text-compare`, `errorMessage` omitido em `UnlockPdfPanel`, `confirm` após conclusão, vazamento em `popstate` e full-reload em rotas Cloud).
4. Regressão de espaçamento em `HTML para PDF`, `18/39` falhas na suíte condicional `windows-pages-e2e.spec.ts` (diálogos nativos bloqueantes e seletores ARIA), no-ops/stubs em `capabilities.rs`, riscos concorrentes/não-atômicos em Rust (`office_engine`, `cloud_identity`, `save_launcher_output`), ambiguidade arquitetural de `/studio` e strings `pt-BR` literais fora de `i18n/pt-BR.ts`.

O objetivo desta especificação é estabelecer o desenho de correção completa e rastreável das 25 falhas (`F01`–`F25`) para elevar o NexoHub à confiabilidade produtiva integral.

---

## 2. Objetivos, Não-Objetivos e Anti-Objetivos

### Objetivos
- **G1:** Eliminar 100% das 25 falhas identificadas (`F01`–`F25`) com testes automatizados (Vitest, Rust `cargo test` e Playwright) que comprovem cada correção.
- **G2:** Garantir que `nexohub-desktop.exe` opere de forma determinística tanto na raiz do repositório quanto em diretório externo instalado (`CWD = %TEMP%` / pasta com espaços), resolvendo runtimes em `AppLocalData`, `Resource`, diretório do executável e desenvolvimento.
- **G3:** Alinhar `HttpDocumentCorePort` e `nexohub-server` aos ADRs 015, 016 e 020, suportando arquivos até o limite de `50 MiB` decodificados sem erro `413` por expansão JSON.
- **G4:** Destravar a suíte `apps/client/e2e/windows-pages-e2e.spec.ts` e `cargo test -p nexohub-core --locked -- --ignored` para execução verde reproduzível.
- **G5:** Resolver formalmente a lacuna de `/studio` (`F11`) via `ADR-022`, alinhar `docs/ARCHITECTURE.md` e remover código/CSS órfão da camada React preservando `packages/domain` e `packages/tool-sdk`.
- **G6:** Zerar strings `pt-BR` hardcoded fora de `apps/client/src/i18n/pt-BR.ts` (`AGENTS.md` Regra 13) e eliminar avisos de `standardFontDataUrl`.

### Não-Objetivos
- Não ativar `cloudEnabled=true` nem habilitar provedores pagos remotos (`ADR-020`).
- Não incorporar binários de LanguageTool, Java, LibreOffice ou modelos CTranslate2 ao instalador base (`ADR-016`, `ADR-019`, `scripts/installer-policy.test.mjs`).
- Não implementar a interface visual completa do `Studio` (`/studio`) nesta entrega.
- Não retomar builds ou suporte para Linux, Android ou iOS (`ADR-010`).

### Anti-Objetivos
- Nunca retornar falso positivo verde na UI ou no backend quando um sidecar, worker ou `commit()` falhar.
- Nunca enviar documentos para servidor remoto na Web sem escolha explícita do usuário (`ADR-001`, `ADR-020`).
- Nunca remover, enfraquecer ou pular testes reais para obter aprovação artificial na CI (`AGENTS.md` Regra 10).

---

## 3. Restrições Arquiteturais e Invariantes

1. **Local-first e imutabilidade (`ADR-001`, `ADR-004`, `AGENTS.md` Regras 3 e 4):** `BrowserDocumentCorePort` permanece o adapter padrão na Web offline; originais importados nunca são mutados.
2. **Fronteira de capacidades (`AGENTS.md` Regra 5, `ADR-014`):** A UI React nunca acessa filesystem, SQLite, shell ou sidecars diretamente; caminhos nativos passam por `grant_broker` e toda exportação usa `documentCore.saveOutputFile` quando disponível.
3. **Backend HTTP stateless (`ADR-015`):** `nexohub-server` isola sessões em `nexohub-sessions`, despacha trabalho síncrono via `spawn_blocking` e impõe teto de `50 MiB` em bytes decodificados do documento.
4. **Honestidade de vitrine (`ADR-016`, `ADR-020`, `PRODUCT.md`):** Ferramentas `desktop-or-cloud` (`word-to-pdf`, `excel-to-pdf`, `powerpoint-to-pdf`) permanecem fora de `httpSupportedToolIds` enquanto `cloudEnabled=false`, e `TauriDocumentCorePort` só aciona motores nativos quando a capacidade correspondente está instalada e o fluxo entrega o formato completo esperado.
5. **LanguageTool (`ADR-018`, `ADR-019`):** Snapshot fixado em `20261027` (`languagetool-commandline.jar` SHA-256 `6c77a1b21ef2102eb7a7c47b6fa0d70b106ea1d63aef478e9fdedc730b57db0c`), sem fallback silencioso em `review_text` no núcleo Rust e sem empacotamento em `nexohub.iss`.
6. **Governança e i18n (`AGENTS.md` Regras 9, 12 e 13):** TypeScript `strict` (sem `any` não justificado); todas as strings voltadas ao usuário em `apps/client/src/i18n/pt-BR.ts`; nenhum `git commit`, PR, merge, release ou deploy sem solicitação explícita.

---

## 4. Abordagens Avaliadas e Escolha

| Abordagem | Descrição | Prós / Contras | Decisão |
|---|---|---|---|
| **A — Estabilização E2E em 4 Ondas (`P0`→`P3`) no Monólito Atual** | Corrige contratos nas fronteiras exatas (`MIME`, geometria OCR `2×`, snapshot LT `20261027`, `bytesBase64` HTTP, `runtime_root()` configurável sem `env::set_var` divergente, extração ZIP segura em `office.suite`, `saveOutputFile`, estado de painéis, hardening Rust e `ADR-022`). | Preserva 100% dos ADRs, cada onda termina verde e testável, zero inchaço no instalador e sem reescrita arriscada. | **Escolhida** |
| **B — Ativar `HttpDocumentCorePort` por padrão e embutir runtimes no instalador** | Injetaria `__NEXOHUB_WEB_MODE__` globalmente e empacotaria LibreOffice/Java/modelos no Inno Setup. | Viola `ADR-001`, `ADR-019`, `ADR-020` e `scripts/installer-policy.test.mjs`; aumentaria o instalador em >800 MB. | **Rejeitada** |
| **C — Construir UI completa de `/studio` junto com o bugfix** | Implementaria árvore documental, `Nexo Layers` e editor visual `NexoFlow` no mesmo ciclo das correções E2E. | Mistura escopo de produto novo com estabilização crítica; contraria `PRODUCT.md` e a decisão do mantenedor. | **Rejeitada** |

---

## 5. Arquitetura das Correções por Subsistema

### 5.1 Contratos IPC, MIME e Persistência (`F01`, `F22`)
- Extrair helper puro `normalizeLauncherOutputMimeType(toolId, rawMimeType)` removendo parâmetros (`;charset=utf-8`), tratando caixa mista e mapeando `text/plain`, `application/zip`, `image/jpeg` e `application/pdf`.
- Alinhar a união `toolId` em `TauriDocumentCorePort.persistLauncherResult` e `crates/nexohub-core/src/commands.rs::record_launcher_result` para incluir `"text-translate"` e `"text-review"` junto aos 9 IDs já suportados.

### 5.2 Editor PDF e Camada de Texto HTML→PDF (`F02`, `F12`)
- `OcrRecognizedLine` em `browser-ocr.ts` passa a carregar `pageWidth` e `pageHeight` reais do canvas onde o OCR foi executado (`scale: 2`).
- `PdfEditorPanel` converte `[x0, y0, x1, y1]` em `width = x1 - x0`, `height = y1 - y0`, normaliza pelas dimensões da página OCR, garante `x + width <= 1` e `y + height <= 1`, escala `fontSize` proporcionalmente à página lógica, propaga `AbortSignal` para cancelar OCR ao desmontar/trocar página, e **somente** atualiza status verde/modo se `await commit(...)` retornar `true`.
- `html-to-pdf-converter.ts` ajusta o cálculo de `fontSize` e posicionamento da camada de texto invisível (limitando `scaleX` e separando tokens sem esticar espaços artificiais) para que a extração via PDF.js preserve espaços simples exatos.

### 5.3 Runtimes Desktop, Sidecars e Superpoderes (`F03`, `F06`, `F07`, `F08`)
- Atualizar o runtime local de desenvolvimento via `scripts/install-languagetool.ps1` para `20261027` (`SHA-256: 6c77a1b2...`).
- Introduzir registro seguro em memória (`OnceLock`/`RwLock`) em `capabilities.rs` (`configure_runtime_root`, `configure_models_dir`), unificando resolução de `NEXOHUB_MODELS_DIR` e `NEXOHUB_TRANSLATION_MODELS_DIR` tanto em Rust quanto em `translation.py`.
- `is_review_installed` verifica layout aninhado (`languagetool/languagetool-commandline.jar`) e layout plano.
- `auto_configure_local_runtimes` (`apps/desktop/src-tauri/src/lib.rs`) pesquisa em ordem determinística: variáveis de ambiente → `BaseDirectory::AppLocalData/runtime` → `BaseDirectory::Resource/runtime` → `<exe_dir>/runtime` → ancestrais de dev.
- `python_engine.rs` resolve `engines/python/src` a partir do executável/ambiente configurado (nunca dependendo apenas de CWD relativo) e valida presença do módulo antes de aceitar `python` do `PATH`.
- `launcher-tool-runner.ts` passa a acionar `execute_ocr` nativo no modo `"text"` (mantendo fallback explícito para `"searchable-pdf"` enquanto não houver gerador vetorial nativo) e `translate_text` nativo para pares suportados quando `translation.neural` estiver instalada.
- `capabilities.rs` substitui no-ops por verificação real de instalação, extrai o `.zip` de `office.suite` reutilizando guardas anti-Zip-Bomb de `office_engine.rs`, e implementa cancelamento cooperativo via `Arc<AtomicBool>` no loop de download.

### 5.4 Web Híbrida (`nexohub-server` + `HttpDocumentCorePort`) (`F04`, `F05`)
- `buildHttpSupportedToolIds({ cloudEnabled = false })` exclui ferramentas `desktop-or-cloud` enquanto `cloudEnabled` for `false` (`ADR-016`, `ADR-020`).
- `nexohub-server` aceita `"extract_pdf_images"` (com alias `"execute_extract_pdf_images"`), `"list_capabilities"` e `"convert_office_document"` (despachado por `spawn_blocking`).
- `ImportDocumentBytesRequest` e `RecordLauncherResultRequest` ganham suporte a `bytesBase64` (`Option<String>`), mantendo retrocompatibilidade com `bytes: Vec<u8>`. O limite decodificado continua em `50 MiB` (`ADR-015`), com `DefaultBodyLimit::max(70 * 1024 * 1024)` no router Axum para o envelope Base64.

### 5.5 Navegação SPA, Exportação, Estado de Painéis e E2E Desktop (`F09`, `F10`, `F13`–`F22`)
- Centralizar exportação em `saveOrDownloadBlob(documentCore, blob, fileName)` nos 5 painéis que usavam `<a download>` direto, com tratamento de erro em `PdfSummarizePanel.handleExportPdf` e cancelamento silencioso quando `saveOutputFile` retorna `false`.
- Substituir `window.location.hash = "#/..."` em `renderSecurityFormPanel.tsx` por callback de navegação `pathname` do `App.tsx`; impedir full-reload em links `/conta`, `/cloud/login` e `/pdf`; corrigir conclusão `emailLink` Desktop em `CloudLoginPage.tsx`.
- Suporte opt-in a `NEXOHUB_E2E_DIALOG_DIR` restrito a ambiente de teste em `apps/desktop/src-tauri/src/lib.rs` (com `grant_broker` dentro desse diretório) + correção dos seletores ARIA em `windows-pages-e2e.spec.ts`.
- Correções pontuais de estado: preservar `reviewedText` em re-revisão (`text-review`) e encapsular `CoreError`; limpar `pdfSummaryResult` antes de nova execução e sanitizar erro (`pdf-summarize`); miniaturas por página e ajuste `start <= end` (`pdf-split`); `.docx`, sequência assíncrona e limpeza em `text-compare`; `errorMessage` em `UnlockPdfPanel`; flag `completedStayInWorkspace` para guard de saída; limpar `initialFilesForTool` em `popstate`; `"pdf-split"` em `isGridTool` e guarda `totalOriginalBytes > 0`.

### 5.6 Hardening Rust, `ADR-022` (`/studio`) e Governança `i18n`/Higiene (`F11`, `F23`, `F24`, `F25`)
- `office_engine.rs`: usar `SensitiveTempDir`, drenar `stderr` em thread auxiliar limitada antes de `try_wait()`, e validar `%20` na URL de `UserInstallation`.
- `cloud_identity` e `save_launcher_output`: usar `atomic_file::write_atomic` e liberar `VAULT_LOCK` antes de chamadas de rede em `refresh_session` (validando `GENERATION` antes de gravar).
- `F11`: Publicar `docs/adr/ADR-022-adiamento-superficie-studio.md`, atualizar `docs/ARCHITECTURE.md`, redirecionar `/studio` via `history.replaceState` para `/pdf` e remover `OpenStudioCTA.tsx`, `RecentProjects.tsx` e `styles/studio.css` não montados (mantendo `packages/domain` e `packages/tool-sdk`).
- `F24`/`F25`: Centralizar literais `pt-BR` em `apps/client/src/i18n/pt-BR.ts`, unificar `standardFontDataUrl` sem warnings em Vitest/browser, validar upload `0 B` em `HtmlToPdfPanel`, resetar input em `ScanToPdfPanel`, gerar ID único por arquivo em `BrowserDocumentCorePort`, normalizar `.nexohub` case-insensitive e ampliar filtro de extensões em `pick_document_file`, alinhar `vite` em `pnpm-workspace.yaml` e atualizar versão em `PRODUCT.md`/`CATALOGO-FERRAMENTAS.md`.
