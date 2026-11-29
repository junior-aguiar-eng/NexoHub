# Changelog

## [0.2.8] - 2026-11-28

### Corrigido — Confiabilidade E2E, Contratos IPC/HTTP e Runtimes (`F01`–`F25`)

- **Contratos IPC, MIME e Persistência (`F01`, `F22`)**: Adicionado `normalizeLauncherOutputMimeType` no cliente para remover parâmetros (`;charset=utf-8`), tratar caixa mista e normalizar tipos de saída; ampliado o conjunto de IDs aceitos em `TauriDocumentCorePort.persistLauncherResult` e `nexohub-core::commands::record_launcher_result` para incluir `"text-review"` e `"text-translate"`; gravação atômica adotada em `save_launcher_output` e preservação do nome original na gravação de arquivos gerados.
- **Editor PDF e HTML→PDF (`F02`, `F12`)**: Correção da conversão geométrica de blocos OCR `[x0, y0, x1, y1]` (canvas 2×) em retângulos normalizados dentro dos limites da página em `PdfEditorPanel`, propagação de `AbortSignal` ao trocar/desmontar página e exibição de sucesso somente após confirmação real de `commit()`; ajuste da camada de texto invisível em `html-to-pdf-converter.ts` para preservar espaços simples na extração via PDF.js e validação contra arquivo vazio (`0 B`).
- **Runtimes Desktop, Sidecars e Superpoderes (`F03`, `F06`, `F07`, `F08`)**: Registro explícito de caminhos (`configure_runtime_root`, `configure_models_dir`), unificação de `NEXOHUB_MODELS_DIR` / `NEXOHUB_TRANSLATION_MODELS_DIR` em Rust e Python, suporte a layout aninhado e plano para `languagetool-commandline.jar` em `capabilities.rs`, descoberta determinística do sidecar `engines/python/src` independente do diretório de trabalho em `python_engine.rs`, ativação do fluxo nativo para `execute_ocr` (modo texto com fallback seguro) e `translate_text`, cancelamento cooperativo de downloads (`Arc<AtomicBool>`), `install_capability` assíncrono em `spawn_blocking` e extração ZIP com `BufReader`/`BufWriter`, validação CRC-32 e limites anti-Zip-Bomb parametrizados em `office_engine.rs`.
- **Web Híbrida e Backend HTTP (`F04`, `F05`)**: `HttpDocumentCorePort` alinhado ao `cloudEnabled=false` (`ADR-020`), ocultando ferramentas `desktop-or-cloud` enquanto a nuvem estiver desabilitada; `nexohub-server` atualizado para aceitar `"extract_pdf_images"`, `"list_capabilities"`, `"convert_office_document"` via `spawn_blocking` e cargas `bytesBase64` (`DefaultBodyLimit` de `70 MiB` para manter teto de `50 MiB` decodificados sem erro `413`).
- **Navegação SPA, Exportação e Estado dos Painéis (`F09`, `F10`, `F13`–`F22`)**: Criação de `saveOrDownloadBlob` para exportação nativa/web unificada em 5 painéis, substituição de links `#/...` por navegação SPA via `onNavigateToTool`, preservação de rotas SPA (`/conta`, `/cloud/login`, `/pdf`) e conclusão `emailLink` Desktop em `CloudLoginPage.tsx`, suporte explícito a `NEXOHUB_E2E_DIALOG_DIR` para a suíte Desktop (`windows-pages-e2e.spec.ts`), correções de estado em `text-review`, `pdf-summarize`, `pdf-split` (`>48` páginas e intervalo invertido), `text-compare` (suporte `.docx` e ordenação assíncrona), `UnlockPdfPanel` (banner único de erro sem duplicação de `role="alert"`), `ScanToPdfPanel`, guarda de saída `completedStayInWorkspace` e restauração de `popstate`.

### Arquitetura, Hardening, i18n e Governança (`F11`, `F23`–`F25`)

- **Adiamento formal de `/studio` (`ADR-022`, `F11`)**: Publicado `docs/adr/ADR-022-adiamento-superficie-studio.md`, alinhado `docs/ARCHITECTURE.md`, redirecionado `/studio` para `/pdf` e removidos 3 arquivos órfãos da camada UI (`OpenStudioCTA.tsx`, `RecentProjects.tsx`, `styles/studio.css`) preservando `packages/domain` e `packages/tool-sdk`.
- **Hardening Rust e Testes Paralelos (`F23`)**: Drenagem limitada de `stderr` e `SensitiveTempDir` em `office_engine.rs`, desbloqueio de `VAULT_LOCK` antes de chamadas de rede em `cloud_identity` com escrita atômica e isolamento de variáveis de ambiente entre testes paralelos via `TEST_ENV_LOCK`.
- **i18n Canônica `pt-BR` e Higiene (`F24`, `F25`)**: Migração completa de strings literais voltadas ao usuário para `apps/client/src/i18n/pt-BR.ts` com teste de conformidade (`i18n-compliance.test.ts`), configuração unificada de `standardFontDataUrl` do PDF.js (`pdfjs-fonts.ts`), IDs únicos por arquivo em `BrowserDocumentCorePort`, alinhamento de override `vite` (`^8.3.7`) em `pnpm-workspace.yaml` e sincronização de versão para `0.2.8`.

### Limitações Conhecidas

- O download automático do snapshot `20261027` do LanguageTool (`languagetool.org`) retorna HTTP `404` na origem oficial; o manifesto do `ADR-018` permanece preservado e o teste `#[ignore]` `language_tool::tests::executes_installed_pt_br_snapshot` aguarda espelho válido ou `-ArchiveDirectory`.
- Os `39` testes `#[ignore]` de `crates/nexohub-server` continuam dependentes de `FIRESTORE_EMULATOR_HOST` em loopback (executados no job `hybrid-ledger-emulator` do CI).

## [0.2.7] - 2026-11-26

### Corrigido — Runtime Desktop & Execução

- **CSP do Tauri WebView2 (`tauri.conf.json`)**: Adicionadas diretivas `'wasm-unsafe-eval'`, `worker-src 'self' blob:`, `frame-src 'self' blob: data:` e origens HTTPS exigidas pelos motores sob demanda (`huggingface.co`, `*.huggingface.co`, `*.hf.co`, `cdn.jsdelivr.net`, `tessdata.projectnaptha.com`, `nexojuris.ia.br`), destravando ferramentas WebAssembly (`pdf-edit`, `pdf-repair`, `pdf-to-pdfa`, `pdf-ocr`, `text-translate`, `pdf-summarize`, `image-*`) e prévia HTML no aplicativo Windows.
- **Tradutor Local no Desktop (`translation-runtime.ts`)**: Removido o bloqueio de modelos remotos na origem Tauri para manter `allowLocalModels = false` e `allowRemoteModels = true` (com cache local via Web Browser Cache), evitando erro de fallback HTML em `/models/`.
- **Conversão Office em Contas Windows com Espaço (`office_engine.rs`)**: Configurado `current_dir(work.path())` e argumentos relativos (`--outdir out` e `input.<ext>`) na chamada ao `soffice.com`, resolvendo falhas de abertura em diretórios de usuário contendo espaços.
- **Miniaturas no Dividir PDF (`DedicatedToolView.tsx`)**: Incluído `pdf-split` na fila sequencial `isGrid`, evitando cancelamento em cascata e cartões presos em `"Carregando prévia..."` ao alternar para a aba *Páginas*.
- **Seletor de Nuvem Desativada (`DedicatedToolView.tsx`, `renderTextAndIntelPanel.tsx`)**: Ocultado `CloudProcessingChoice` quando `cloudAccount.status().enabled` é falso, removendo a opção inativa de nuvem no OCR e na Tradução.

### Corrigido — Layout e Dimensionamento das Mesas (`1100×720`)

- **Dividir PDF (`tools-panels.css`)**: Estilização completa do campo de intervalos `.ilovepdf-pages-input-field` na aba *Páginas*.
- **HTML para PDF (`HtmlToPdfPanel.tsx`)**: Restaurado padding interno da área do documento, compactada a barra superior e substituído `h-96` fixo por layout flexível em toda a altura útil.
- **Traduzir Texto (`TranslateDocumentPanel.tsx`)**: Compactados os seletores e campo de nomes preservados para manter o painel *Tradutor Inteligente* e sua área de saída visíveis sem corte a `1100×720`.
- **Resumir PDF com IA (`PdfSummarizePanel.tsx`, `PdfSummarizePanel.css`, `ToolWorkspace.css`)**: Alinhados botão *Todas as ferramentas* e título na mesma linha e compactados os cards laterais para exibir todos os 3 modos de síntese.
- **Juntar PDF (`pt-BR.ts`)**: Atualizada a instrução lateral obsoleta para refletir a reordenação por arraste dos cartões.
- **Organizar / Remover / Extrair Páginas (`tools-panels.css`)**: Ajustada a altura das miniaturas para `155px` e espaçamento do grid para acomodar múltiplas fileiras sem corte.
- **Editor de PDF (`PdfEditorPanel.css`)**: Compactada a barra de ferramentas e ajustada a altura do palco para `calc(100vh - 185px)`, eliminando rolagem externa a `1100×720`.
- **Proteger PDF (`ProtectPdfPanel.tsx`, `pt-BR.ts`)**: Adicionado padding na área de prévia, movido o selo do algoritmo de criptografia para o cabeçalho sem cobrir o documento e ajustado placeholder de confirmação de senha.
- **PDF para Excel (`PdfToExcelPanel.tsx`)**: Adicionado padding no painel principal, limitada a altura do palco visual para exibir a *Prévia Tabular dos Dados* acima da dobra e alinhados os campos de região lógica pela base.
- **Comparar Textos e Revisar Texto (`tools-panels.css`, `ReviewDocumentPanel.tsx`)**: Adicionado padding horizontal em `.document-compare-panel` e altura flexível na saída revisada para manter a borda inferior visível.

## [0.2.6] - 2026-11-16

### Adicionado e Modernizado

- **Dropzone Global em Tela Cheia (`GlobalDropzone.tsx`)**:
  - Detecção imediata de arrasto de arquivos sobre qualquer ponto da interface com overlay animado tátil e responsivo.
  - Reconhecimento automático de tipo de arquivo (PDF único ou múltiplo, imagens ou misto) oferecendo atalhos contextuais diretos de 1 clique (*Unir PDF, Comprimir, OCR, Converter em PDF*).
  - Suporte a cancelamento tátil e tecla `Esc`.
- **Encadeamento Contínuo de Ferramentas / Tool Chaining (`ToolChainingBar.tsx`)**:
  - Sugestões contextuais na tela de sucesso, permitindo encadear tarefas sucessivas de processamento (ex: Comprimir ou Numerar após Unir; Converter em PDF após Comprimir Imagem).
  - Transição de arquivos direta em memória RAM (*zero re-upload*, *zero latência de rede* e garantia estrita de privacidade/retenção zero).
- **Ações Rápidas em Miniaturas Visuais (`PdfPageGridPanel.tsx`)**:
  - Controles flutuantes sobre as miniaturas de páginas no hover e navegação por teclado para girar 90° e excluir páginas individualmente com agilidade.
- **Presets de Numeração Forense PJe e Tribunais (`PageNumbersPdfPanel.tsx` e `pdf-engine.ts`)**:
  - Novos formatos jurídicos brasileiros: `Fls. X de Y (Forense)` e `Fls. X (PJe / Tribunais)`.
  - Suporte a prefixo de peticionamento eletrônico e número de processo (ex.: `Processo 0001234-56.2026.8.26.0100 - Fls. 1`) com estampa vetorial precisa e pré-visualização sincronizada.
- **Onda 3 Documental Local (`pdf-to-pdfa`, Suíte Office e `pdf-summarize`)**:
  - Conversão e validação local para **PDF/A-1b e PDF/A-2b** (`ISO 19005`) com perfil ICC sRGB embutido, metadados XMP e verificação de conformidade estrutural.
  - Conversores Office bidirecionais (`word-to-pdf`, `excel-to-pdf`, `powerpoint-to-pdf` e `pdf-to-powerpoint`) com detecção e instalação guiada do superpoder `office.suite` (LibreOffice headless em perfil temporário isolado) no Windows Desktop e motor integrado no container Cloud Run.
  - **Resumir PDF com IA Local (`pdf-summarize`)** com Qwen2.5 0.5B Instruct ONNX em Web Worker, 3 modos de síntese (*Resumo Executivo*, *Obrigações e Datas*, *Por Seção*) e citações verificáveis `[p. X]` clicáveis.
- **Edição Inline no Palco e Ergonomia das Mesas**:
  - Edição direta de blocos de texto no canvas do `PdfEditorPanel` com preservação de fonte/tamanho/cor e cobertura automática do trecho original.
  - Reordenação direta de miniaturas por arraste via Pointer Events (`usePointerReorder`) compatível com Web e Tauri WebView2.
  - Grade visual de miniaturas em `SplitPdfPanel`, prévia rápida de HTML com debounce para arquivos grandes, ampliação dos limites operacionais de entrada e página informativa de bibliotecas opcionais no instalador Windows (`installer/nexohub.iss`).

### Segurança e Hardening

- **Waves 1 a 4 de Hardening Desktop, Motores e Servidor**:
  - Concessões tipadas de arquivos-fonte (`grant_source_file`), escopo estrito de pasta `.nexohub`, bloqueio de caminhos UNC/SMB em diálogos nativos, remoção de `cloud_identity_get_token` da superfície pública IPC e proteção contra symlinks/reparse points em `blobs/` e `.staging`.
  - Orçamentos de páginas, pixels e memória nos motores Python, PDF.js, HTML-para-PDF, conversores Office e downloads de superpoderes com validação de tamanho e SHA-256 em streaming.
  - Limites de sessão concorrente, semáforo de rotas pesadas e validação estrita de parâmetros no `nexohub-server`, além de pinagem de imagens e permissões mínimas em workflows CI/CD e `Dockerfile`.

## [0.2.5] - 2026-11-10

### Adicionado e Modernizado

- **Área da Conta & Gestão de Cotas**: Dashboard visual em tempo real para cotas gratuitas mensais de OCR, Tradução e Office (`CloudQuotaDashboard.tsx`), indicador de renovação e seletor persistente de preferência de processamento (*Estritamente Local* vs *Híbrido Inteligente*) em `CloudAccountPage.tsx`.
- **Aprimoramento de Ferramentas WebAssembly (WASM)**:
  - Feedback de progresso percentual real e estágios em Web Workers (`image-processing.worker.ts`), refletido dinamicamente no botão de ação da área de trabalho (`DedicatedToolView.tsx`).
  - Prévia dinâmica em tempo real do tamanho estimado de arquivos comprimidos em `ImageCompressPanel.tsx` e `CompressPdfPanel.tsx`.
  - Placeholder fluido com animação shimmer para carregamento assíncrono de miniaturas de páginas via PDFium (`LazyPageThumbnail.tsx`).
- **Ponte de Execução em Nuvem Híbrida (ADR-020)**:
  - Port de processamento remoto (`cloud-processing.ts`) integrando cotações prévias (`/quotes`), autorização explícita de upload (`authorize-upload`), transmissão efêmera de arquivos e acompanhamento de jobs sob cotas gratuitas.
  - Seletor tátil de modo de execução e consentimento (`CloudProcessingChoice.tsx`) em ferramentas pesadas (`pdf-ocr` e `text-translate`), com garantia formal de privacidade e descarte imediato em memória (retenção zero).
- **Runtime e Toolchain**: Atualização para Node.js 26 LTS e pnpm 11.19.0 em todos os workflows de CI/CD (`ci.yml`, `main.yml`, `release.yml`, `security.yml`), Dockerfile de produção e `package.json`.
- **Deploy em Produção**: Pipeline do Google Cloud Run automatizado e validado em produção (`https://nexojuris.ia.br/hub/`).

### Corrigido e Otimizado

- **Segurança e Navegação Anônima**: Tratamento robusto contra `SecurityError` em `localStorage` e `sessionStorage` para janelas anônimas ou restritas (`App.tsx`, `useRecentOperations.ts`, `test-setup.ts`).
- **IPC Desktop Binário**: Otimização no adaptador Tauri (`tauri-document-core.ts`) para despachar `Uint8Array` nativamente, acelerando o throughput e reduzindo o consumo de memória ao trafegar documentos.
- **Eliminação de Vazamento de Memória**: Ciclo de vida com descarte imediato e preventivo de `blob:` Object URLs via `useRef` e cleanup no `DedicatedToolView.tsx`, impedindo retenção indevida de memória em lotes de imagens e prévias de PDF.
- **Manutenibilidade**: Remoção de código morto de rotas de tradução do launcher em `launcher-tool-runner.ts` com cobertura de testes dedicada (`launcher-translation-routing.test.ts`), mantendo a integridade dos artefatos certificados Q-C0.

## [0.2.4] - 2026-10-30

### Corrigido

- Removidos os arquivos do monograma antigo, incluindo ícones legados de outras plataformas.
- README público e imagens de teste usam o camaleão aprovado; teste de regressão impede o retorno dos arquivos antigos.
- O ícone principal do aplicativo Windows e dos atalhos permanece o camaleão.

### Limites

- LanguageTool e Java continuam opcionais. O instalador permanece sem assinatura Authenticode.
- Esta versão não altera os limites documentados do OCR e da tradução.

## [0.2.3] - 2026-10-29

### Adicionado

- Campo “Nomes a preservar” na tradução local: os nomes informados são mantidos literalmente.

### Validação e limites

- Validado o cache do tradutor após fechar e reabrir o aplicativo 0.2.2, inclusive com WebView2 offline.
- Ampliados os testes Windows de exportação PNG, JPG e XLSX, com reabertura dos arquivos.
- A preservação dos nomes pode reduzir o contexto da tradução ao redor deles; a saída exige revisão.
- Interrupções intermitentes de download e baixa qualidade de OCR na fotografia investigada continuam com os limites registrados na documentação.
- LanguageTool e Java permanecem opcionais. O instalador não possui assinatura Authenticode.

## [0.2.2] - 2026-10-29

### Corrigido

- Evita bloqueio da interface Windows ao escolher pastas, documentos ou local de salvamento.
- Ajusta a espera pela prévia no teste de imagens em lote para evitar falhas intermitentes.

### Validação e limites

- Os fluxos Windows foram exercitados com documentos de teste, incluindo a escolha de pasta
  e o salvamento de um PDF pelo diálogo nativo.
- A validação não cobre todas as combinações de formatos, opções, documentos e dispositivos.

## [0.2.1] - 2026-10-28

### Corrigido

- Carregamento dos workers de comparação, reparo e edição de PDF no Windows.
- Ajuste da página e proporção das imagens inseridas na mesa de edição.
- Salvamento nativo de formatos de imagem e documentos gerados pelas ferramentas.
- OCR com opções de idioma e PDF pesquisável, e tradução pelo motor local no Windows.
- Organização das ferramentas de edição e comparação e rótulos no catálogo e no OCR.
- Acesso a fontes e prévias locais conforme a política de conteúdo do aplicativo.

### Limites

- OCR e tradução podem exigir download de recursos no primeiro uso. LanguageTool e Java
  permanecem opcionais no instalador Windows x64.
- Os testes locais não cobriram o processamento de todas as ferramentas no Windows.

## [0.2.0] - 2026-10-27

### Entrega

- Consolidação das ferramentas documentais e de imagem, com revisão das mesas,
  prévias e exportações; Q-C0 mantém 35 perfis restritos documentados.
- Instalador Windows com o logo atual do camaleão, incluindo atualização dos
  ícones de atalhos em upgrades.
- LanguageTool e Java fora do instalador: preparo opcional por download oficial,
  com hashes e revisão textual local, conforme ADR-019.
- Atualização do Tokio para 1.53.3 para corrigir RUSTSEC-2026-0386 e reconciliação
  dos E2E com o catálogo integrado e capturas portáveis.

### Limites

- Os perfis de qualidade têm os limites descritos em `docs/quality`; esta versão
  não amplia a homologação para todos os documentos ou ambientes.
- DOC-C2 permanece fora da homologação desta entrega. PDF para Word já integra
  o catálogo e não recebe certificação de qualidade por esta publicação.
- O instalador é destinado ao Windows x64. O runtime opcional exige download;
  não se declara suporte desktop a outras plataformas.

## Histórico de desenvolvimento

- CMP-C1: navegação por alterações filtradas, ajuste de escala, prévias por demanda e relatório
  de comparação com fonte local incorporada, texto completo paginado e glifos ausentes explícitos.

Todas as alterações relevantes serão registradas neste arquivo. O projeto usa versionamento
semântico e os canais `alpha`, `beta`, `rc` e estável.

## [Não publicado] - 2026-10-23

### Adicionado

- **PDF para Word (`pdf-to-word`)**:
  - Implementação do motor de conversão real `pdf-to-word-converter.ts` combinando a extração estruturada de texto via `pdfjs-dist` com a reconstrução semântica de parágrafos, estilos tipográficos (negrito/itálico) e quebras de página nativas gerando arquivos OpenXML binários `.docx` válidos e editáveis através da biblioteca `docx` (MIT).
  - Tela dedicada `PdfToWordPanel` com progresso de conversão, painel analítico com contagem de páginas processadas, palavras e parágrafos estruturados, comparação de tamanho, prévia dos blocos extraídos, botão de download do `.docx` e banner preventivo com link para OCR caso o PDF seja digitalizado sem texto vetorial.
  - Testes unitários do motor e da interface gráfica no Vitest e teste de ponta a ponta no Playwright.
  - Expansão do catálogo de ferramentas ativas para 36 ferramentas operacionais.

- **Reparar PDF (`pdf-repair`)**:
  - Implementação do motor de recuperação resiliente `pdf-repair-engine.ts` capaz de higienizar cabeçalhos corrompidos (`%PDF-`), remover lixo inicial/BOM, restaurar marcadores truncados no rodapé (`%%EOF`, `startxref`), reconectar referências a Cross-Reference Streams (`/Type /XRef`) e resgatar páginas íntegras página a página.
  - Tela dedicada `PdfRepairPanel` exibindo diagnóstico detalhado de reparo (Xref, Trailer, EOF, Cabeçalho, contagem de páginas salvas e comparação de bytes recuperados vs. originais) com pré-visualização de página e botão de download.
  - Cobertura integral com 6 testes unitários no motor e testes de interface no Vitest, além de cenário de qualidade ponta a ponta no Playwright.

### Modificado

- Editor PDF navega na revisão validada por renderização isolada e cache LRU de páginas;
  download e histórico permanecem canônicos. Payloads do histórico têm orçamento com aviso de
  truncamento; a marca de salvamento não mantém imagens já descartadas.

- Editor PDF com motivos de incompatibilidade por objeto e pré-verificação de caracteres antes
  de aplicar a edição. Corpus de fontes completa/subconjunto, preservação de campos e histórico;
  objetos com recorte interno ou mapeamento ambíguo ficam somente para consulta.

- Ocultar PDF com preservação opcional em perfil restrito via PDFium existente, remoção nativa,
  limpeza de metadados e recusa de recursos não homologados. Modo imagem permanece padrão.
  Revisão renderiza o arquivo do download; cancelamento, retorno às tarjas e ações responsivas.

- Formulários PDF com prévia dos valores atuais, atualização com debounce, cancelamento de
  renders obsoletos e navegação do campo às suas páginas. Download usa os bytes da revisão
  validada. Erros de fonte bloqueiam a saída; achatamento elimina referências de widgets
  preservando anotações independentes. Entrada incompatível é recusada e há opção de trocar PDF.

- Mesas de PDF com navegação, salto de página, zoom de 50–300% e ajuste à largura compartilhados
  em oito ferramentas. Prévias limitadas e canceláveis; zoom preserva opções e coordenadas de
  exportação. Corrigida a oclusão de controles na mesa de PDF para Markdown.

- Resultados de imagem com antes/depois, dimensões, formatos e bytes reais por arquivo; totais do
  lote separados do ZIP. Perfis PNG descrevem esforço sem perdas e JPEG informa fundo branco.
  AVIF avaliado externamente, ainda condicionado à homologação e sem nova dependência de runtime.
- Composição avançada dentro da marca d’água de imagens, com textos, formas, imagens, ordem e
  desfazer/refazer. Prévia e PNG exportado usam o mesmo renderizador local; importações pendentes
  bloqueiam a execução. Fluxo rápido e codecs existentes preservados.
- Recorte de imagens com alças, zoom, pan e teclado por Cropper.js 2.3.1 carregado sob demanda;
  campos numéricos e motor de exportação preservados. Projeção da imagem e da seleção verificada
  em diferentes larguras, com transparência, EXIF e fallback se o editor visual não carregar.
- Complementação integrada aos planos existentes de PDF/Imagem, edição, comparação, estabilização
  e conversões, com responsáveis e dependências no roadmap. Primeira etapa web: inspeção e remoção
  de imagens do lote nas seis ferramentas, recorte validado antes do processamento e previsão de
  redimensionamento coerente com a saída de cada item. Sem novos motores ou dependências.
- Website publicado em `/hub/`, com base configurável no build, navegação e recursos compatíveis com subpasta e testes nos dois modos de publicação. O subdomínio antigo redireciona com 301, preservando caminhos e parâmetros.
- Deploy do website direcionado ao serviço `nexohub-hub` no projeto do balanceador, com build `/hub/`, publicação por digest após a CI e conferência automática do website, API e redirecionamentos. Falha na conferência restaura o tráfego anterior.

- **Fonte Única de Disponibilidade (`tool-availability.ts`)**: Eliminação de duplicações de listas de ferramentas entre Runner, Launcher e adaptadores de Document Core (Browser, Tauri e HTTP), garantindo consistência estrita e paridade funcional completa de 34 ferramentas operacionais.
- **Saneamento de Contratos de Ferramentas**:
  - Rebaixamento de `word-to-pdf` e `pdf-to-word` do registro ativo para `plannedToolManifests`, aguardando ADR formal de motor de renderização Office.
  - Correção do contrato de saída de `text-translate` de `["text/plain", "application/pdf"]` para estritamente `["text/plain"]`.
  - Documentação da semântica de executor preferencial vs. fallback resiliente no `docs/TOOL-SPEC.md`.
- **Catálogo Canônico de Ferramentas**: Criação de `docs/CATALOGO-FERRAMENTAS.md` mapeando as 34 ferramentas ativas e as 8 ferramentas planejadas/pendentes de especificação ou ADR.
- **Alinhamento do Roadmap**: Expansão do `docs/ROADMAP.md` com as fases 17 a 20 (Reparação de PDF, Motor Office, PDF/A e PDF Intelligence Local).

### Corrigido

- **Mesas de ferramentas web:** correção de recorte fora dos limites, opções sobrepostas nos
  painéis de imagem e transbordamentos móveis em tradução, comparação textual e formulários.
  Tokens e resets do Tailwind passam a preservar superfícies, bordas, tipografia e estados ativos.
- **Prévias coerentes e legíveis:** marca d'água de imagem renderizada pelo motor de exportação,
  áreas maiores para rotação/marca d'água, página correta ao pular capa na numeração e
  carregamento incremental de miniaturas PDF além da página 48.
- **Regressões de interface:** cenários de navegador verificam layout com arquivos carregados,
  pixels da prévia e dimensões do download na raiz e em `/hub/`.
- **Responsividade e Transbordo Mobile (390px)**: Ocultação dos rótulos visuais do alternador PDF/Imagem em telas menores que 480px, preservando os nomes acessíveis e os alvos de toque.
- **Compatibilidade Windows em Testes E2E**: Passagem de caminho local com separador final a `standardFontDataUrl` nos testes Playwright, usando `fileURLToPath` para suportar caminhos Windows e POSIX sem falha de carregamento de fontes.
- **Suíte E2E**: Restauração da aprovação integral de 100% dos testes Playwright (97 aprovados).

## [0.1.1] - 2026-10-22

### Adicionado

- **Catálogo Expandido com 13 Ferramentas Reais**: Ativação e consolidação de executores no client e no core para Imagem para PDF (`images-to-pdf`), PDF para JPG (`pdf-to-jpg`), Marca d'Água (`pdf-watermark`), Numeração de Páginas (`pdf-page-numbers`), Reconhecimento Óptico de Caracteres (`pdf-ocr`), Revisão Textual (`text-review`) e Tradução Rápida Offline (`text-translate`).
- **Plano de Fundo Parallax Elegante (`ParallaxBackground`)**: Tipografia flutuante discreta com nomes reais das ferramentas em 3 camadas de profundidade, suavizada por interpolação LERP em `requestAnimationFrame` e com respeito a `prefers-reduced-motion`.
- **Reset de Rolagem Ergonômico**: Posicionamento automático da viewport no topo da tela (`window.scrollTo`) ao selecionar ferramentas da grade ou navegar pelo histórico do navegador.

### Modificado

- **Uniformização Visual & Design System**: Alinhamento estético entre cabeçalho e rodapé com a identidade oficial do NexoHub (preto/coral `#e11d48`), eliminando resquícios de paletas legadas.
- **Ergonomia Ampliada**: Cabeçalho elevado para 74px e blocos de ferramentas ampliados para largura mínima de 270px, padding de 1.75rem e ícones destacados de 48px.
- **Sincronização Integral da Documentação**: Atualização profunda de `README.md`, `docs/PRODUCT.md`, `docs/DESIGN-SYSTEM.md`, `docs/ROADMAP.md`, `docs/ARCHITECTURE.md` e `docs/TOOL-SPEC.md`, eliminando status obsoletos e refletindo fielmente a capacidade operacional real da plataforma.

## [0.1.0] - 2026-09-30

### Adicionado

- **Telas Dedicadas por Ferramenta**: Interface interativa de 2 colunas para Organizador de PDF (com grade visual e rotação de miniaturas), Compressor de PDF (com estimativas de redução), Scanner OCR animado, Comparador textual e Corretor gramatical.
- **Integração Studio e Superpoderes**: Acesso unificado a partir do Launcher com suporte à promoção de Quick Tools para fluxos estruturados (`NexoFlow`) e ativação de módulos locais no modal de capacidades.
- **Cobertura Playwright E2E**: Validação de ponta a ponta de 23 cenários canônicos de navegação, transformação documental, persistência imutável e auditoria de linhagem SQLite.
- **Estabilização de Ferramentas Nativas e Web**: Executores de Organizar, Juntar, Dividir, Rotacionar, Comprimir PDF e Comparar Textos integrados ao Tool Runner, com cálculo honesto de compressão e gravação de artifacts derivados.
- **Empacotador Inno Setup Unificado**: Instalador desktop Windows único com verificação de subsistema GUI (sem terminal fantasma) e bootstrapper WebView2 Authenticode.
- **Auditoria multiplataforma de licenças**: Ajuste no `scripts/audit-licenses.mjs` com modo `--check` resiliente a variações de quebra de linha entre ambientes Linux/Windows.
- **Pipelines reproduzíveis**: Cobertura contínua para TypeScript/Node.js, Rust no Windows, Python 3.14 via `uv`, Playwright E2E, Gitleaks e auditoria de licenças.

### Removido

- **Extirpação de microserviço remoto e containers**: Remoção definitiva de `services/engine-api` (FastAPI/Celery/Redis) e `docker-compose.yml`, eliminando riscos de licença AGPLv3 (Ghostscript) e restaurando a garantia de processamento 100% offline.
- **Expurgo do subsistema Supabase Auth**: Desinstalação da dependência `@supabase/supabase-js` e exclusão do módulo `features/account`, eliminando telemetria e contas em nuvem em estrita aderência ao `docs/PRODUCT.md`.

### Corrigido

- **Desacoplamento e conformidade de `DedicatedToolView`**: Canalização da execução de ferramentas estritamente através do `documentCore` canônico, eliminando requisições HTTP e fallbacks com caminhos não concedidos pelo `grant_broker`.
- **Internacionalização canônica pt-BR**: Normalização das saudações na interface sem termos pessoais fixados.
- **Divisão de chunks no Vite**: Configuração de `manualChunks` desacoplando `pdfjs-dist` e `pdf-lib` para carregamento otimizado.
- Compatibilidade de supply-chain com `pnpm 11` via `ignore-scripts=true` no `.npmrc`.
- Atualização da crate `rustls >= 0.23.45` no `Cargo.lock` eliminando advisory de segurança detectado pelo `cargo-deny`.
- Resolução de permissão `pull-requests: read` no Gitleaks do GitHub Actions.
