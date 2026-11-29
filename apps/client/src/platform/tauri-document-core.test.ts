import { afterEach, describe, expect, it, vi } from "vitest";
import * as browserOcr from "./browser-ocr";
import * as browserTranslator from "./browser-translator";
import { type LauncherToolInput, runLauncherTool } from "./launcher-tool-runner";
import { normalizeLauncherOutputMimeType, TauriDocumentCorePort } from "./tauri-document-core";

describe("normalizeLauncherOutputMimeType", () => {
  it("normaliza parâmetros charset e caixa mista para text/plain", () => {
    expect(normalizeLauncherOutputMimeType("pdf-ocr", "Text/Plain; charset=UTF-8")).toBe(
      "text/plain",
    );
    expect(normalizeLauncherOutputMimeType("pdf-split", "application/zip; name=out.zip")).toBe(
      "application/zip",
    );
    expect(normalizeLauncherOutputMimeType("pdf-to-jpg", "IMAGE/JPEG; quality=90")).toBe(
      "image/jpeg",
    );
    expect(normalizeLauncherOutputMimeType("text-translate", "application/octet-stream")).toBe(
      "text/plain",
    );
    expect(normalizeLauncherOutputMimeType("text-review", "")).toBe("text/plain");
    expect(normalizeLauncherOutputMimeType("pdf-merge", "")).toBe("application/pdf");
  });
});

describe("TauriDocumentCorePort", () => {
  afterEach(() => {
    delete window.__TAURI_INTERNALS__;
    vi.restoreAllMocks();
  });

  it("declara motores nativos core para OCR e tradução com fallback seguro no runner", () => {
    const port = new TauriDocumentCorePort();
    expect(port.ocrEngine).toBe("core");
    expect(port.translationEngine).toBe("core");
  });

  it("envia o resultado ao diálogo nativo de salvamento", async () => {
    const invoke = vi.fn(async () => "C:/Saidas/resultado.pdf");
    window.__TAURI_INTERNALS__ = {
      invoke: invoke as unknown as NonNullable<Window["__TAURI_INTERNALS__"]>["invoke"],
    };
    const port = new TauriDocumentCorePort();

    const saved = await port.saveOutputFile({
      blob: new Blob([new Uint8Array([1, 2, 3])], { type: "application/pdf" }),
      fileName: "resultado.pdf",
    });

    expect(saved).toBe(true);
    expect(invoke).toHaveBeenCalledWith("save_launcher_output", {
      request: { fileName: "resultado.pdf", bytes: new Uint8Array([1, 2, 3]) },
    });
  });

  it("importa o original, executa compressão nativa e lê o artifact derivado", async () => {
    const calls: Array<{ command: string; request: Record<string, unknown> }> = [];
    window.__TAURI_INTERNALS__ = {
      invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
        const request = args?.request as Record<string, unknown>;
        calls.push({ command, request });
        if (command === "pick_project_folder") return { path: "C:/Projetos", name: "Projetos" };
        if (command === "open_project") throw { code: "PROJECT_NOT_FOUND" };
        if (command === "create_project") return { id: "project-1" };
        if (command === "import_document_bytes")
          return {
            document: { id: "document-1" },
            artifact: { id: "original-1" },
          };
        if (command === "compress_pdf")
          return { artifact: { id: "derived-1" }, operation: { id: "operation-1" } };
        if (command === "read_artifact_bytes") return [1, 2, 3];
        throw new Error(`Comando inesperado: ${command}`);
      }) as unknown as NonNullable<Window["__TAURI_INTERNALS__"]>["invoke"],
    };

    const port = new TauriDocumentCorePort();
    const file = new File([new Uint8Array([7, 8, 9])], "contrato.pdf", { type: "application/pdf" });
    const result = await port.executePdfTool({
      toolId: "pdf-compress",
      file,
      compressionLevel: "extreme",
    });
    expect(new Uint8Array(await result.arrayBuffer())).toEqual(new Uint8Array([1, 2, 3]));
    expect(calls.map(({ command }) => command)).toEqual([
      "pick_project_folder",
      "open_project",
      "create_project",
      "import_document_bytes",
      "compress_pdf",
      "read_artifact_bytes",
    ]);
    expect(calls.find(({ command }) => command === "import_document_bytes")?.request).toMatchObject(
      {
        projectPath: "C:/Projetos/NexoHub.nexohub",
        bytes: new Uint8Array([7, 8, 9]),
        title: "contrato.pdf",
      },
    );
    expect(calls.find(({ command }) => command === "read_artifact_bytes")?.request).toMatchObject({
      artifactId: "derived-1",
    });
    expect(calls.find(({ command }) => command === "compress_pdf")?.request).toMatchObject({
      compressionLevel: 9,
    });
  });

  it("registra a junção com os dois originals e retorna os bytes persistidos", async () => {
    const calls: Array<{ command: string; request: Record<string, unknown> }> = [];
    window.__TAURI_INTERNALS__ = {
      invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
        const request = args?.request as Record<string, unknown>;
        calls.push({ command, request });
        if (command === "pick_project_folder") return { path: "C:/Projetos" };
        if (command === "open_project") return { id: "project-1" };
        if (command === "import_document_bytes") {
          const index = calls.filter((call) => call.command === "import_document_bytes").length;
          return { document: { id: `document-${index}` }, artifact: { id: `original-${index}` } };
        }
        if (command === "record_launcher_result") return { artifact: { id: "derived-1" } };
        if (command === "read_artifact_bytes") return [1, 2, 3];
        throw new Error(`Comando inesperado: ${command}`);
      }) as unknown as NonNullable<Window["__TAURI_INTERNALS__"]>["invoke"],
    };

    const port = new TauriDocumentCorePort();
    const result = await port.persistLauncherResult({
      toolId: "pdf-merge",
      files: [new File(["a"], "a.pdf"), new File(["b"], "b.pdf")],
      output: new Blob([new Uint8Array([4, 5, 6])], { type: "application/pdf" }),
      parameters: {},
    });
    expect(new Uint8Array(await result.arrayBuffer())).toEqual(new Uint8Array([1, 2, 3]));
    expect(calls.find((call) => call.command === "record_launcher_result")?.request).toMatchObject({
      projectPath: "C:/Projetos/NexoHub.nexohub",
      documentId: "document-1",
      inputArtifactIds: ["original-1", "original-2"],
      toolId: "pdf-merge",
      bytes: new Uint8Array([4, 5, 6]),
    });
  });

  it("normaliza MIME com charset para text/plain em pdf-ocr e text-review", async () => {
    const calls: Array<{ command: string; request: Record<string, unknown> }> = [];
    window.__TAURI_INTERNALS__ = {
      invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
        const request = args?.request as Record<string, unknown>;
        calls.push({ command, request });
        if (command === "pick_project_folder") return { path: "C:/Projetos" };
        if (command === "open_project") return { id: "project-1" };
        if (command === "import_document_bytes") {
          const index = calls.filter((call) => call.command === "import_document_bytes").length;
          return { document: { id: `document-${index}` }, artifact: { id: `original-${index}` } };
        }
        if (command === "record_launcher_result") return { artifact: { id: "derived-1" } };
        if (command === "read_artifact_bytes") return [...new TextEncoder().encode("abc")];
        throw new Error(`Comando inesperado: ${command}`);
      }) as unknown as NonNullable<Window["__TAURI_INTERNALS__"]>["invoke"],
    };

    const port = new TauriDocumentCorePort();
    const pdfFile = new File(["%PDF-1.4"], "doc.pdf", { type: "application/pdf" });
    await port.persistLauncherResult({
      toolId: "pdf-ocr",
      files: [pdfFile],
      output: new Blob(["abc"], { type: "text/plain;charset=utf-8" }),
      parameters: {},
    });
    await port.persistLauncherResult({
      toolId: "text-review",
      files: [new File(["abc"], "nota.txt", { type: "text/plain" })],
      output: new Blob(["abc"], { type: "text/plain;charset=utf-8" }),
      parameters: {},
    });

    const recordCalls = calls.filter((call) => call.command === "record_launcher_result");
    expect(recordCalls).toHaveLength(2);
    expect(recordCalls[0]?.request).toMatchObject({
      toolId: "pdf-ocr",
      mimeType: "text/plain",
    });
    expect(recordCalls[1]?.request).toMatchObject({
      toolId: "text-review",
      mimeType: "text/plain",
    });
  });

  it("chama execute_ocr nativo quando ocrEngine === core e ocrOutputMode === text", async () => {
    const calls: Array<{ command: string; request: Record<string, unknown> }> = [];
    window.__TAURI_INTERNALS__ = {
      invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
        const request = args?.request as Record<string, unknown>;
        calls.push({ command, request });
        if (command === "pick_project_folder") return { path: "C:/Projetos/NexoHub.nexohub" };
        if (command === "open_project") return { id: "project-1" };
        if (command === "import_document_bytes")
          return { document: { id: "doc-1" }, artifact: { id: "art-1" } };
        if (command === "execute_ocr")
          return {
            text: "CONTRATO SOCIAL",
            pages: 1,
            lines: [
              { pageNumber: 1, text: "CONTRATO SOCIAL", confidence: 0.99, bounds: [0, 0, 1, 0.1] },
            ],
            engine: "rapidocr",
          };
        if (command === "record_launcher_result") return { artifact: { id: "derived-1" } };
        if (command === "read_artifact_bytes")
          return [...new TextEncoder().encode("CONTRATO SOCIAL")];
        throw new Error(`Comando inesperado: ${command}`);
      }) as unknown as NonNullable<Window["__TAURI_INTERNALS__"]>["invoke"],
    };

    const browserOcrSpy = vi.spyOn(browserOcr, "performBrowserOcr");
    const port = new TauriDocumentCorePort();
    const input: LauncherToolInput = {
      files: [new File(["%PDF-1.4"], "contrato.pdf", { type: "application/pdf" })],
      splitMode: "pages",
      splitIntervals: [],
      mergeIntervals: false,
      selectedPages: [],
      pages: [],
      rotateAngle: 0,
      compressionLevel: "recommended",
      firstText: "",
      secondText: "",
      ocrOutputMode: "text",
    };

    const result = await runLauncherTool(port, "pdf-ocr", input);
    expect(await result.blob.text()).toBe("CONTRATO SOCIAL");
    expect(result.fileName).toBe("contrato_ocr.txt");
    expect(calls.some((c) => c.command === "execute_ocr")).toBe(true);
    expect(browserOcrSpy).not.toHaveBeenCalled();
  });

  it("não falha com searchableFailed quando ocrEngine === core e ocrOutputMode === searchable-pdf", async () => {
    const searchableBytes = new Uint8Array([37, 80, 68, 70, 45, 49, 46, 52]);
    const calls: Array<{ command: string; request: Record<string, unknown> }> = [];
    window.__TAURI_INTERNALS__ = {
      invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
        const request = args?.request as Record<string, unknown>;
        calls.push({ command, request });
        if (command === "pick_project_folder") return { path: "C:/Projetos/NexoHub.nexohub" };
        if (command === "open_project") return { id: "project-1" };
        if (command === "import_document_bytes")
          return { document: { id: "doc-1" }, artifact: { id: "art-1" } };
        if (command === "record_launcher_result") return { artifact: { id: "derived-1" } };
        if (command === "read_artifact_bytes") return [...searchableBytes];
        throw new Error(`Comando inesperado: ${command}`);
      }) as unknown as NonNullable<Window["__TAURI_INTERNALS__"]>["invoke"],
    };

    const browserOcrSpy = vi.spyOn(browserOcr, "performBrowserOcr").mockResolvedValue({
      text: "Texto pesquisável",
      lines: [],
      searchablePdfBytes: searchableBytes,
      pages: 1,
      pageResults: [],
      pageReports: [],
      engine: "tesseract.js",
    });

    const port = new TauriDocumentCorePort();
    const input: LauncherToolInput = {
      files: [new File(["%PDF-1.4"], "scan.pdf", { type: "application/pdf" })],
      splitMode: "pages",
      splitIntervals: [],
      mergeIntervals: false,
      selectedPages: [],
      pages: [],
      rotateAngle: 0,
      compressionLevel: "recommended",
      firstText: "",
      secondText: "",
      ocrOutputMode: "searchable-pdf",
    };

    const result = await runLauncherTool(port, "pdf-ocr", input);
    expect(result.fileName).toBe("scan_ocr_pesquisavel.pdf");
    expect(new Uint8Array(await result.blob.arrayBuffer())).toEqual(searchableBytes);
    expect(browserOcrSpy).toHaveBeenCalledOnce();
    expect(calls.some((c) => c.command === "execute_ocr")).toBe(false);
  });

  it("usa translate_text nativo para par instalado e faz fallback para navegador quando indisponível", async () => {
    const calls: Array<{ command: string; request: Record<string, unknown> }> = [];
    window.__TAURI_INTERNALS__ = {
      invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
        const request = args?.request as Record<string, unknown>;
        calls.push({ command, request });
        if (command === "list_translation_models") {
          return {
            models: [
              {
                modelId: "opus-mt-tc-big-en-pt",
                name: "OPUS EN->PT",
                family: "opus-mt-tc-big",
                sourceLanguages: ["en"],
                targetLanguages: ["pt", "pt-BR"],
                license: "CC-BY-4.0",
                isReady: true,
              },
            ],
          };
        }
        if (command === "translate_text") {
          return {
            text: "Olá mundo",
            sourceLanguage: "en",
            targetLanguage: "pt",
            modelId: String(request.modelId ?? ""),
            segments: 1,
          };
        }
        if (command === "pick_project_folder") return { path: "C:/Projetos/NexoHub.nexohub" };
        if (command === "open_project") return { id: "project-1" };
        if (command === "import_document_bytes") {
          return { document: { id: "doc-1" }, artifact: { id: "art-1" } };
        }
        if (command === "record_launcher_result") return { artifact: { id: "derived-1" } };
        if (command === "read_artifact_bytes") {
          const lastRecord = [...calls]
            .reverse()
            .find((call) => call.command === "record_launcher_result");
          const bytes = lastRecord?.request.bytes;
          return bytes instanceof Uint8Array ? [...bytes] : [];
        }
        throw new Error(`Comando inesperado: ${command}`);
      }) as unknown as NonNullable<Window["__TAURI_INTERNALS__"]>["invoke"],
    };

    const port = new TauriDocumentCorePort();
    const browserSpy = vi.spyOn(browserTranslator, "performBrowserTranslation").mockResolvedValue({
      translatedText: "Hola mundo (browser)",
      sourceLang: "en",
      targetLang: "es",
      engine: "transformers.js-m2m100",
    });

    const baseInput: LauncherToolInput = {
      files: [new File(["Hello world"], "doc.txt", { type: "text/plain" })],
      splitMode: "pages",
      splitIntervals: [],
      mergeIntervals: false,
      selectedPages: [],
      pages: [],
      rotateAngle: 0,
      compressionLevel: "recommended",
      firstText: "Hello world",
      secondText: "",
      translationSourceLang: "en",
      translationTargetLang: "pt",
    };

    const nativeResult = await runLauncherTool(port, "text-translate", baseInput);
    expect(await nativeResult.blob.text()).toBe("Olá mundo");
    expect(calls.find((c) => c.command === "translate_text")?.request).toMatchObject({
      modelId: "opus-mt-tc-big-en-pt",
      sourceLanguage: "en",
      targetLanguage: "pt",
    });
    expect(browserSpy).not.toHaveBeenCalled();

    const fallbackResult = await runLauncherTool(port, "text-translate", {
      ...baseInput,
      translationTargetLang: "es",
    });
    expect(await fallbackResult.blob.text()).toBe("Hola mundo (browser)");
    expect(browserSpy).toHaveBeenCalledOnce();
  });
});
