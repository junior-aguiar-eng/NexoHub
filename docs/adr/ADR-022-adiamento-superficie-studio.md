# ADR-022: Adiamento da superfície visual Studio (`/studio`) fora da vitrine ativa

- **Estado:** aceito em 27/11/2026.
- **Relação:** [ADR-002 (Monólito modular)](ADR-002-modular-monolith.md), [ADR-003 (Document Artifact Graph)](ADR-003-document-artifact-graph.md), [ADR-005 (Tool Registry)](ADR-005-tool-registry.md) e [ADR-013 (Receitas NexoFlow)](ADR-013-receitas-nexoflow.md).

---

## 1. Contexto

O NexoHub consolidou sua experiência produtiva em duas superfícies ativas no mesmo client React/TypeScript (`apps/client`):

1. **Hub de Ferramentas (Home):** catálogo prático nos modos PDF/texto (`/pdf`) e Imagem (`/img`).
2. **Telas Dedicadas (`DedicatedToolView`):** mesas de trabalho focadas por ferramenta, com prévia em tela única, opções reais do executor e encadeamento entre ferramentas.

Paralelamente, uma superfície visual mais ampla denominada **Studio** (`Nexo Layers` e `NexoFlow`, originalmente prevista na rota `/studio`) não integra a vitrine ativa do produto (`docs/PRODUCT.md`), que adota critério estrito de não expor rotas incompletas, simuladas ou cartões `"Em breve"`.

Contudo, permaneciam no repositório artefatos órfãos de interface sem montagem em produção (`OpenStudioCTA.tsx`, `RecentProjects.tsx` e `styles/studio.css`) e ausência de normalização explícita para a rota `/studio` em `apps/client/src/App.tsx`. Ao mesmo tempo, os contratos de domínio, grafo de artifacts, âncoras, revisões textuais e o motor puro de receitas DAG já estavam implementados e testados em `packages/domain`, `packages/contracts` e `packages/tool-sdk`.

---

## 2. Decisão

1. **Adiamento formal da superfície visual Studio:** a interface visual `Studio` (`Nexo Layers` / `NexoFlow`) e a rota `/studio` permanecem **adiadas** e fora da vitrine ativa do NexoHub até eventual decisão futura de produto e arquitetura.
2. **Normalização de rota `/studio`:** em `apps/client/src/App.tsx`, acessos à rota `/studio` (ou rotas desconhecidas que não correspondam a `/`, `/pdf`, `/img`, `ROUTE_TOOL_MAP` ou rotas de conta tratadas no roteador raiz) são normalizados imediatamente para `withAppBase("/pdf")` via `window.history.replaceState`, renderizando o Hub sem montar componentes do Studio.
3. **Limpeza de código e CSS órfãos na UI:** remover os artefatos visuais não montados (`apps/client/src/features/launcher/OpenStudioCTA.tsx`, `apps/client/src/features/launcher/RecentProjects.tsx` e `apps/client/src/styles/studio.css`), migrando previamente para `apps/client/src/styles/launcher.css` apenas os estilos ativos da `CommandPalette` (`.command-*`) que residiam naquele arquivo.
4. **Preservação integral do núcleo e dos contratos:** manter **100% intactos** `packages/domain`, `packages/contracts` e `packages/tool-sdk` (incluindo `packages/tool-sdk/src/recipe-runner.ts` e os contratos do [ADR-013](ADR-013-receitas-nexoflow.md)), preservando a base testada para uma eventual fase futura.

---

## 3. Consequências

- **Positivas:** elimina código e CSS mortos do bundle do client web/desktop, garante comportamento determinístico e honesto para acessos diretos ou históricos à rota `/studio` e mantém a documentação arquitetural alinhada ao produto entregue.
- **Preservação de investimento técnico:** nenhuma invariante do Document Artifact Graph nem o executor topológico `RecipeRunner` são descartados; uma retomada futura do Studio partirá de contratos e testes já estáveis.
- **Restrição operacional:** novas entregas não devem reintroduzir chamadas visuais, links ou rotas `/studio` na vitrine ativa sem novo ADR autorizando sua ativação e critérios de aceite.
