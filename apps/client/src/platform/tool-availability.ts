import { coreToolRegistry } from "@nexohub/tool-registry";
import type { ToolPlatformAvailability } from "@nexohub/tool-sdk";

const quickManifests = coreToolRegistry.list("quick");

/**
 * Conjunto canônico de identificadores de ferramentas registradas no catálogo do NexoHub.
 */
export const activeToolIds: ReadonlySet<string> = new Set(
  quickManifests.map((manifest) => manifest.id),
);

/**
 * Ferramentas 100% locais em navegador offline (WebAssembly/Canvas/Workers).
 */
export const universalBrowserToolIds: ReadonlySet<string> = new Set(
  quickManifests
    .filter((manifest) => !manifest.availability || manifest.availability === "universal")
    .map((manifest) => manifest.id),
);

/**
 * Conjunto de ferramentas disponíveis no navegador offline (PWA/Website sem backend híbrido).
 * Ferramentas que dependem de Superpoder Desktop ou Nuvem Opcional não aparecem como locais offline.
 */
export const browserSupportedToolIds: ReadonlySet<string> = universalBrowserToolIds;

/**
 * Ferramentas suportadas no aplicativo desktop (Tauri/Windows).
 * Inclui todas as ferramentas universais além das que exigem Superpoderes instaláveis localmente.
 */
export const tauriSupportedToolIds: ReadonlySet<string> = activeToolIds;

/**
 * Constrói o conjunto de ferramentas suportadas via adapter HTTP Document Core (Web Híbrida).
 * Exclui ferramentas exclusivas de Superpoder Desktop sempre, e ferramentas de Nuvem Opcional
 * ("hybrid-cloud") quando `cloudEnabled` é falso (padrão ADR-020).
 */
export function buildHttpSupportedToolIds(options?: {
  cloudEnabled?: boolean;
}): ReadonlySet<string> {
  const cloudEnabled = Boolean(options?.cloudEnabled);
  return new Set(
    quickManifests
      .filter((manifest) => {
        if (manifest.availability === "desktop-superpower") {
          return false;
        }
        if (manifest.availability === "hybrid-cloud" && !cloudEnabled) {
          return false;
        }
        return true;
      })
      .map((manifest) => manifest.id),
  );
}

/**
 * Ferramentas suportadas via adapter HTTP Document Core com `cloudEnabled: false` por padrão.
 */
export const httpSupportedToolIds: ReadonlySet<string> = buildHttpSupportedToolIds({
  cloudEnabled: false,
});

export const OFFICE_TOOL_IDS: ReadonlySet<string> = new Set([
  "word-to-pdf",
  "excel-to-pdf",
  "powerpoint-to-pdf",
  "pdf-to-powerpoint",
]);

export function isOfficeToolId(toolId: string): boolean {
  return OFFICE_TOOL_IDS.has(toolId);
}

export function getToolPlatformAvailability(toolId: string): ToolPlatformAvailability {
  return coreToolRegistry.get(toolId)?.availability ?? "universal";
}
