import { withAppBase } from "./app-paths";

const isNodeEnv =
  typeof process !== "undefined" &&
  Boolean((process as { versions?: { node?: string } }).versions?.node);

const isTestEnv =
  isNodeEnv ||
  Boolean(
    typeof globalThis !== "undefined" &&
      (globalThis as unknown as { process?: { env?: { NODE_ENV?: string } } }).process?.env
        ?.NODE_ENV === "test",
  );

function resolveNodeStandardFontsDir(): string | undefined {
  const nodeProcess = process as unknown as {
    cwd: () => string;
    getBuiltinModule?: (id: string) => unknown;
  };
  const fs = nodeProcess.getBuiltinModule?.("node:fs") as
    | { existsSync: (p: string) => boolean }
    | undefined;
  const pathMod = nodeProcess.getBuiltinModule?.("node:path") as
    | { resolve: (...parts: string[]) => string }
    | undefined;
  if (!fs || !pathMod) return undefined;

  const cwd = nodeProcess.cwd();
  const candidates = [
    pathMod.resolve(cwd, "public/standard_fonts"),
    pathMod.resolve(cwd, "apps/client/public/standard_fonts"),
  ];
  const found = candidates.find((candidate) => fs.existsSync(candidate));
  if (!found) return undefined;
  return found.replaceAll("\\", "/").replace(/\/?$/, "/");
}

/**
 * Resolve a URL ou caminho base para as fontes padrão do PDF.js (`standard_fonts/`).
 * No navegador (inclusive Web Workers e subpaths como `/hub/`), usa `withAppBase("standard_fonts/")`.
 * Em Node/Vitest, resolve o diretório local `public/standard_fonts/` sem disparar avisos de URL inválida.
 */
export function getPdfjsStandardFontDataUrl(): string | undefined {
  if (
    !isTestEnv &&
    typeof globalThis.location?.origin === "string" &&
    globalThis.location.origin !== "null"
  ) {
    return new URL(withAppBase("standard_fonts/"), globalThis.location.origin).href;
  }
  if (isNodeEnv) {
    return resolveNodeStandardFontsDir();
  }
  return undefined;
}
