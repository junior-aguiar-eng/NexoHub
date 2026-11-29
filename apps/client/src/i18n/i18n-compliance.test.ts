import fs from "node:fs";
import path from "node:path";
import { PDFDocument, StandardFonts } from "pdf-lib";
import * as pdfjsLib from "pdfjs-dist/legacy/build/pdf.mjs";
import { describe, expect, it, vi } from "vitest";
import { getPdfjsStandardFontDataUrl } from "../platform/pdfjs-fonts";
import { ptBR } from "./pt-BR";

const CLIENT_SRC = path.resolve(import.meta.dirname, "..");

function collectSourceFiles(dir: string): string[] {
  const results: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name === "__fixtures__") continue;
      results.push(...collectSourceFiles(full));
    } else if (/\.(ts|tsx)$/.test(entry.name) && !/\.test\.(ts|tsx)$/.test(entry.name)) {
      results.push(full);
    }
  }
  return results;
}

describe("Conformidade i18n e fontes padrão PDF.js (F24)", () => {
  it("catálogo pt-BR não possui valores vazios ou apenas espaços", () => {
    const entries = Object.entries(ptBR);
    expect(entries.length).toBeGreaterThan(100);
    for (const [key, value] of entries) {
      expect(typeof value, `Chave ${key} deve ser string`).toBe("string");
      expect(value.trim().length, `Chave ${key} não pode estar vazia`).toBeGreaterThan(0);
    }
  });

  it("todas as chaves usadas em translate(...) existem no catálogo pt-BR", () => {
    const files = [
      ...collectSourceFiles(path.join(CLIENT_SRC, "features")),
      ...collectSourceFiles(path.join(CLIENT_SRC, "platform")),
    ];
    const missing: string[] = [];
    const callRegex = /\btranslate\(\s*"([^"]+)"\s*\)/g;
    for (const file of files) {
      const content = fs.readFileSync(file, "utf8");
      for (const match of content.matchAll(callRegex)) {
        const key = match[1];
        if (!Object.hasOwn(ptBR, key)) {
          missing.push(`${path.relative(CLIENT_SRC, file)}: ${key}`);
        }
      }
    }
    expect(missing).toEqual([]);
  });

  it("não deixa textos pt-BR literais em componentes TSX de features/", () => {
    const featureFiles = collectSourceFiles(path.join(CLIENT_SRC, "features")).filter((file) =>
      file.endsWith(".tsx"),
    );
    const violations: string[] = [];
    for (const file of featureFiles) {
      const lines = fs.readFileSync(file, "utf8").split(/\r?\n/);
      let inBlockComment = false;
      lines.forEach((rawLine, idx) => {
        const line = rawLine.trim();
        if (inBlockComment) {
          if (line.includes("*/")) inBlockComment = false;
          return;
        }
        if (line.startsWith("/*") || line.startsWith("{/*")) {
          if (!line.includes("*/")) inBlockComment = true;
          return;
        }
        if (
          line.startsWith("//") ||
          line.startsWith("*") ||
          line.startsWith("import ") ||
          /console\.(log|warn|error|debug|info)/.test(line)
        ) {
          return;
        }
        const withoutInlineComment = line
          .replace(/\{\/\*[\s\S]*?\*\/\}/g, "")
          .replace(/\/\/.*$/, "");
        if (/[À-ÖØ-öø-ÿ]/.test(withoutInlineComment)) {
          violations.push(`${path.relative(CLIENT_SRC, file)}:${idx + 1}: ${withoutInlineComment}`);
        }
      });
    }
    expect(violations).toEqual([]);
  });

  it("resolve standardFontDataUrl local no Vitest sem avisos do pdfjs-dist", async () => {
    const fontDataUrl = getPdfjsStandardFontDataUrl();
    expect(fontDataUrl).toBeTruthy();
    expect(fontDataUrl?.endsWith("/")).toBe(true);

    const doc = await PDFDocument.create();
    const font = await doc.embedFont(StandardFonts.Helvetica);
    const page = doc.addPage([300, 200]);
    page.drawText("Teste NexoHub Helvetica", { x: 24, y: 140, size: 14, font });
    const bytes = await doc.save();

    const warnSpy = vi.spyOn(console, "warn").mockImplementation(() => {});
    const logSpy = vi.spyOn(console, "log").mockImplementation(() => {});
    try {
      const task = pdfjsLib.getDocument({
        data: bytes.slice(),
        standardFontDataUrl: fontDataUrl,
        useSystemFonts: false,
      });
      const pdf = await task.promise;
      try {
        expect(pdf.numPages).toBe(1);
        const loadedPage = await pdf.getPage(1);
        const textContent = await loadedPage.getTextContent();
        const combined = textContent.items
          .filter((item) => "str" in item)
          .map((item) => ("str" in item ? item.str : ""))
          .join(" ");
        expect(combined).toContain("Teste NexoHub Helvetica");
      } finally {
        await task.destroy();
      }

      const combinedWarnings = [...warnSpy.mock.calls, ...logSpy.mock.calls]
        .flat()
        .map(String)
        .join("\n");
      expect(combinedWarnings).not.toContain("standardFontDataUrl");
      expect(combinedWarnings).not.toContain("Unable to load font data");
    } finally {
      warnSpy.mockRestore();
      logSpy.mockRestore();
    }
  });
});
