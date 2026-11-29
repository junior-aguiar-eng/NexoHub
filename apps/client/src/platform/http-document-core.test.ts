import { asArtifactId, asDocumentId } from "@nexohub/domain";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HttpDocumentCorePort } from "./http-document-core";

describe("HttpDocumentCorePort", () => {
  let port: HttpDocumentCorePort;
  const baseUrl = "https://nexohub.nexojuris.ia.br";

  beforeEach(() => {
    vi.restoreAllMocks();
    port = new HttpDocumentCorePort(baseUrl);
  });

  it("usa a subpasta no backend HTTP padrão sem atingir a API da raiz", async () => {
    vi.stubEnv("BASE_URL", "/hub/");
    try {
      const fetchSpy = vi.spyOn(globalThis, "fetch").mockResolvedValue(
        new Response(JSON.stringify({ path: "/tmp/sessao.nexohub", name: "Sessão" }), {
          status: 200,
          headers: { "X-NexoHub-Session": "credencial-temporaria" },
        }),
      );
      await new HttpDocumentCorePort().invoke("pick_project_folder", {});
      expect(fetchSpy).toHaveBeenCalledWith(
        "/hub/api/v1/invoke/pick_project_folder",
        expect.any(Object),
      );
    } finally {
      vi.unstubAllEnvs();
    }
  });

  it("preserva MIME textual com charset ao registrar resultado OCR", async () => {
    const bytes = [...new TextEncoder().encode("Ação reconhecida")];
    const invoke = vi.fn(async (command: string) => {
      if (command === "import_document_bytes")
        return { document: { id: "doc" }, artifact: { id: "orig" } };
      if (command === "record_launcher_result") return { artifact: { id: "out" } };
      if (command === "read_artifact_bytes") return bytes;
      return {};
    });
    Object.assign(port, {
      ensureProject: async () => ({ path: "/tmp/auditoria", name: "Auditoria" }),
      invoke,
    });
    const result = await port.persistLauncherResult({
      toolId: "pdf-ocr",
      files: [new File(["scan"], "scan.png", { type: "image/png" })],
      output: new Blob(["Ação reconhecida"], { type: "text/plain;charset=utf-8" }),
      parameters: {},
    });
    expect(invoke).toHaveBeenCalledWith(
      "record_launcher_result",
      expect.objectContaining({ mimeType: "text/plain" }),
    );
    expect(result.type).toBe("text/plain");
    expect(await result.text()).toBe("Ação reconhecida");
  });

  it("reutiliza a sessão e envia sua credencial nas chamadas seguintes", async () => {
    const folder = { path: "/tmp/sessao.nexohub", name: "Sessão Web" };
    const fetchSpy = vi
      .spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(
        new Response(JSON.stringify(folder), {
          status: 200,
          headers: { "X-NexoHub-Session": "credencial-temporaria" },
        }),
      )
      .mockResolvedValueOnce(new Response("[]", { status: 200 }));

    const folders = await Promise.all([
      port.invoke("pick_project_folder", {}),
      port.invoke("pick_project_folder", {}),
    ]);
    expect(folders).toEqual([folder, folder]);
    await port.invoke("list_documents", { projectPath: folder.path });
    expect(fetchSpy).toHaveBeenCalledTimes(2);
    expect(fetchSpy).toHaveBeenLastCalledWith(
      `${baseUrl}/api/v1/invoke/list_documents`,
      expect.objectContaining({
        headers: expect.objectContaining({ Authorization: "Bearer credencial-temporaria" }),
      }),
    );
  });

  it("rejeita sessão sem credencial e permite tentar a alocação novamente", async () => {
    const folder = { path: "/tmp/sessao.nexohub", name: "Sessão Web" };
    vi.spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(new Response(JSON.stringify(folder), { status: 200 }))
      .mockResolvedValueOnce(
        new Response(JSON.stringify(folder), {
          status: 200,
          headers: { "X-NexoHub-Session": "nova-credencial" },
        }),
      );
    await expect(port.invoke("pick_project_folder", {})).rejects.toThrow(/credencial/i);
    await expect(port.invoke("pick_project_folder", {})).resolves.toEqual(folder);
  });

  it("inicializa o projeto uma única vez em chamadas concorrentes", async () => {
    const folder = { path: "/tmp/projeto-concorrente.nexohub", name: "Sessão Web" };
    let creations = 0;
    vi.spyOn(globalThis, "fetch").mockImplementation(async (url) => {
      if (String(url).endsWith("pick_project_folder")) {
        return new Response(JSON.stringify(folder), {
          headers: { "X-NexoHub-Session": "credencial-concorrente" },
        });
      }
      if (String(url).endsWith("open_project")) {
        return new Response(JSON.stringify({ code: "PROJECT_NOT_FOUND" }), { status: 404 });
      }
      creations++;
      return creations === 1
        ? new Response(JSON.stringify({ id: "projeto-1" }))
        : new Response(JSON.stringify({ code: "PROJECT_ALREADY_EXISTS" }), { status: 409 });
    });
    await expect(Promise.all([port.ensureProject(), port.ensureProject()])).resolves.toEqual([
      folder,
      folder,
    ]);
    expect(creations).toBe(1);
  });

  it("permite abrir nova sessão após a credencial da própria sessão ser recusada", async () => {
    const first = { path: "/tmp/antiga.nexohub", name: "Sessão Web" };
    const next = { path: "/tmp/nova.nexohub", name: "Sessão Web" };
    vi.spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(
        new Response(JSON.stringify(first), {
          headers: { "X-NexoHub-Session": "credencial-antiga" },
        }),
      )
      .mockResolvedValueOnce(new Response(JSON.stringify({ id: "projeto-antigo" })))
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ code: "PERMISSION_DENIED" }), { status: 403 }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify(next), {
          headers: { "X-NexoHub-Session": "credencial-nova" },
        }),
      )
      .mockResolvedValueOnce(new Response(JSON.stringify({ id: "projeto-novo" })));
    await port.ensureProject();
    await expect(port.invoke("list_documents", { projectPath: first.path })).rejects.toMatchObject({
      code: "PERMISSION_DENIED",
    });
    await expect(port.ensureProject()).resolves.toEqual(next);
  });

  it("preserva a própria sessão quando outro projeto tem acesso recusado", async () => {
    const folder = { path: "/tmp/proprio.nexohub", name: "Sessão Web" };
    const fetchSpy = vi
      .spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(
        new Response(JSON.stringify(folder), {
          headers: { "X-NexoHub-Session": "credencial-propria" },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ code: "PERMISSION_DENIED" }), { status: 403 }),
      );
    await port.invoke("pick_project_folder", {});
    await expect(
      port.invoke("list_documents", { projectPath: "/tmp/outro.nexohub" }),
    ).rejects.toMatchObject({ code: "PERMISSION_DENIED" });
    await expect(port.invoke("pick_project_folder", {})).resolves.toEqual(folder);
    expect(fetchSpy).toHaveBeenCalledTimes(2);
  });

  it("envia comandos via HTTP POST para /api/v1/invoke/:command e retorna resposta", async () => {
    const fakeResponse = {
      project: { id: "proj-1", name: "Projeto Teste", path: "/tmp/teste" },
    };

    const fetchSpy = vi.spyOn(globalThis, "fetch").mockResolvedValueOnce(
      new Response(JSON.stringify(fakeResponse), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      }),
    );

    const result = await port.invoke("create_project", {
      projectPath: "/tmp/teste",
      name: "Projeto Teste",
    });

    expect(fetchSpy).toHaveBeenCalledWith(
      `${baseUrl}/api/v1/invoke/create_project`,
      expect.objectContaining({
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Accept: "application/json",
        },
        body: JSON.stringify({
          projectPath: "/tmp/teste",
          name: "Projeto Teste",
        }),
      }),
    );
    expect(result).toEqual(fakeResponse);
  });

  it("propaga código estruturado e mensagem de erro quando a API HTTP retorna erro", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValueOnce(
      new Response(
        JSON.stringify({
          code: "INVALID_ARGUMENT",
          message: "Parâmetro inválido fornecido.",
        }),
        {
          status: 400,
          headers: { "Content-Type": "application/json" },
        },
      ),
    );

    await expect(
      port.invoke("compress_pdf", {
        projectPath: "/tmp/teste",
        documentId: asDocumentId("doc-1"),
        artifactId: asArtifactId("art-1"),
        compressionLevel: 6,
      }),
    ).rejects.toMatchObject({
      code: "INVALID_ARGUMENT",
      message: "Parâmetro inválido fornecido.",
    });
  });

  it("trata erro de conexão de rede como NETWORK_ERROR estruturado", async () => {
    vi.spyOn(globalThis, "fetch").mockRejectedValueOnce(new Error("Failed to fetch"));

    await expect(
      port.invoke("list_documents", {
        projectPath: "/tmp/teste",
      }),
    ).rejects.toMatchObject({
      code: "NETWORK_ERROR",
      message: expect.stringContaining("Failed to fetch"),
    });
  });

  it("gerencia o ciclo de vida completo de ensureProject e executePdfTool", async () => {
    const fetchSpy = vi
      .spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            path: "/tmp/sessao-1.nexohub",
            name: "Sessão Web",
          }),
          { status: 200, headers: { "X-NexoHub-Session": "credencial-do-projeto" } },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            id: "proj-1",
            path: "/tmp/sessao-1.nexohub",
            name: "Sessão Web",
          }),
          { status: 200 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            document: { id: "doc-1", title: "contrato.pdf" },
            artifact: { id: "art-orig-1" },
          }),
          { status: 200 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            artifact: { id: "art-cmp-1" },
            operation: { id: "op-cmp-1" },
          }),
          { status: 200 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify([37, 80, 68, 70]), {
          status: 200,
        }),
      );

    const file = new File([new Uint8Array([1, 2, 3, 4])], "contrato.pdf", {
      type: "application/pdf",
    });

    const resultBlob = await port.executePdfTool({
      toolId: "pdf-compress",
      file,
      compressionLevel: "recommended",
    });

    expect(resultBlob).toBeInstanceOf(Blob);
    expect(resultBlob.type).toBe("application/pdf");
    expect(fetchSpy).toHaveBeenCalledTimes(5);

    // Verifica que o blob foi armazenado e pode ser recuperado
    const cachedBlob = port.getArtifactBlob("art-cmp-1");
    expect(cachedBlob).toBe(resultBlob);

    // Gera URL de visualização
    const blobUrl = port.getArtifactBlobUrl("art-cmp-1");
    expect(blobUrl).toBeDefined();
    port.revokeArtifactBlobUrl("art-cmp-1");
  });

  it("salva arquivo no navegador disparando download", async () => {
    const clickSpy = vi.fn();
    const originalCreateElement = document.createElement.bind(document);
    vi.spyOn(document, "createElement").mockImplementation((tagName: string) => {
      const el = originalCreateElement(tagName);
      if (tagName === "a") {
        el.click = clickSpy;
      }
      return el;
    });

    const blob = new Blob(["conteudo"], { type: "text/plain" });
    const success = await port.saveOutputFile({ blob, fileName: "resultado.txt" });

    expect(success).toBe(true);
    expect(clickSpy).toHaveBeenCalled();
  });

  it("envia bytesBase64 (sem array bytes) em executePdfTool e persistLauncherResult", async () => {
    const invocations: Array<{ command: string; request: Record<string, unknown> }> = [];
    const invoke = vi.fn(async (command: string, request: Record<string, unknown>) => {
      invocations.push({ command, request });
      if (command === "import_document_bytes") {
        return { document: { id: "doc-b64" }, artifact: { id: "orig-b64" } };
      }
      if (command === "compress_pdf" || command === "record_launcher_result") {
        return { artifact: { id: "out-b64" }, operation: { id: "op-b64" } };
      }
      if (command === "read_artifact_bytes") {
        return [37, 80, 68, 70];
      }
      return {};
    });
    Object.assign(port, {
      ensureProject: async () => ({ path: "/tmp/b64.nexohub", name: "Base64" }),
      invoke,
    });

    const inputBytes = new Uint8Array(40 * 1024);
    inputBytes.set([37, 80, 68, 70, 45, 49, 46, 55], 0);
    for (let i = 8; i < inputBytes.length; i++) {
      inputBytes[i] = i % 251;
    }
    const outputBytes = new Uint8Array([37, 80, 68, 70, 45, 79, 85, 84]);

    await port.executePdfTool({
      toolId: "pdf-compress",
      file: new File([inputBytes], "grande.pdf", { type: "application/pdf" }),
      compressionLevel: "recommended",
    });

    await port.persistLauncherResult({
      toolId: "pdf-rotate",
      files: [new File([inputBytes], "girar.pdf", { type: "application/pdf" })],
      output: new Blob([outputBytes], { type: "application/pdf" }),
      parameters: { degrees: 90 },
    });

    const importCalls = invocations.filter((c) => c.command === "import_document_bytes");
    expect(importCalls).toHaveLength(2);
    for (const call of importCalls) {
      expect(call.request).not.toHaveProperty("bytes");
      expect(typeof call.request.bytesBase64).toBe("string");
      expect(Buffer.from(call.request.bytesBase64 as string, "base64")).toEqual(
        Buffer.from(inputBytes),
      );
    }

    const recordCall = invocations.find((c) => c.command === "record_launcher_result");
    expect(recordCall).toBeDefined();
    expect(recordCall?.request).not.toHaveProperty("bytes");
    expect(recordCall?.request.bytesBase64).toBe(Buffer.from(outputBytes).toString("base64"));
  });
});
