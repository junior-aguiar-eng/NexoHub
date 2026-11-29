import { asArtifactId, asDocumentId } from "@nexohub/domain";
import { PDFDocument } from "pdf-lib";
import { describe, expect, it } from "vitest";
import { BrowserDocumentCorePort } from "./browser-document-core";
import { translateTextLocally } from "./browser-translation";

describe("BrowserDocumentCorePort Real Capabilities", () => {
  it("dicionário simples preserva quebras de linha", () => {
    const inputEnglish =
      "Contract Agreement\nThe parties agree to the following terms and conditions.";
    const translated = translateTextLocally(inputEnglish, "en", "pt");

    expect(translated).toContain("Contrato");
    expect(translated).toContain("Acordo");
    expect(translated).toContain("partes");
    expect(translated).toContain("termos e condições");
  });

  it("não apresenta o dicionário como tradução neural", async () => {
    const port = new BrowserDocumentCorePort();
    await expect(
      port.invoke("translate_text", {
        text: "Confidentiality clause\nAll documents are protected under applicable law.",
        sourceLanguage: "en",
        targetLanguage: "pt",
      }),
    ).rejects.toThrow();
  });

  it("não fabrica OCR quando o artifact de entrada não existe", async () => {
    const port = new BrowserDocumentCorePort();
    const defaultPath = "/meus-documentos/dossie-local";
    const docId = asDocumentId("doc-ocr-test");
    const artId = asArtifactId("art-ocr-test");

    await expect(
      port.invoke("execute_ocr", {
        projectPath: defaultPath,
        documentId: docId,
        artifactId: artId,
      }),
    ).rejects.toThrow();
  });

  it("não informa instalação de capacidade sem instalar arquivos", async () => {
    const port = new BrowserDocumentCorePort();
    await expect(
      port.invoke("install_capability", { capabilityId: "translation.neural" }),
    ).rejects.toThrow();
  });

  it("rejeita importação sem arquivo selecionado", async () => {
    const port = new BrowserDocumentCorePort();
    await expect(
      port.invoke("import_document", {
        projectPath: "/meus-documentos/pasta-local",
        sourcePath: "ausente.pdf",
        mimeType: "application/pdf",
      }),
    ).rejects.toThrow();
  });

  it("registra PDF comprimido válido e preserva o original", async () => {
    const source = await PDFDocument.create();
    source.addPage([200, 200]);
    const bytes = await source.save();
    const file = new File([bytes as unknown as BlobPart], "contrato.pdf", {
      type: "application/pdf",
    });
    const port = new BrowserDocumentCorePort();
    const path = "/meus-documentos/pasta-local";
    const staged = port.registerUploadedFile(file);
    const imported = await port.invoke("import_document", {
      projectPath: path,
      sourcePath: staged.path,
      mimeType: file.type,
    });
    const result = await port.invoke("compress_pdf", {
      projectPath: path,
      documentId: imported.document.id,
      artifactId: imported.artifact.id,
      compressionLevel: 2,
    });
    const derived = port.getArtifactBlob(result.artifact.id);
    if (!derived) throw new Error("Artifact derivado ausente");
    expect((await PDFDocument.load(await derived.arrayBuffer())).getPageCount()).toBe(1);
    const original = port.getArtifactBlob(imported.artifact.id);
    if (!original) throw new Error("Artifact original ausente");
    expect(new Uint8Array(await original.arrayBuffer())).toEqual(bytes);
    const lineage = await port.invoke("get_document_lineage", {
      projectPath: path,
      documentId: imported.document.id,
    });
    expect(lineage.edges).toHaveLength(1);
  });

  it("gera chaves únicas ao registrar dois arquivos com o mesmo nome sem sobrescrever o primeiro", async () => {
    const port = new BrowserDocumentCorePort();
    const projectPath = "/meus-documentos/pasta-local";
    const fileA = new File([new Uint8Array([1, 2, 3, 4])], "doc.pdf", { type: "application/pdf" });
    const fileB = new File([new Uint8Array([5, 6, 7, 8, 9])], "doc.pdf", {
      type: "application/pdf",
    });

    const stagedA = port.registerUploadedFile(fileA);
    const stagedB = port.registerUploadedFile(fileB);
    expect(stagedA.path).not.toBe(stagedB.path);
    expect(stagedA.name).toBe("doc.pdf");
    expect(stagedB.name).toBe("doc.pdf");

    const importedA = await port.invoke("import_document", {
      projectPath,
      sourcePath: stagedA.path,
      mimeType: stagedA.mimeType,
    });
    const importedB = await port.invoke("import_document", {
      projectPath,
      sourcePath: stagedB.path,
      mimeType: stagedB.mimeType,
    });

    const blobA = port.getArtifactBlob(importedA.artifact.id);
    const blobB = port.getArtifactBlob(importedB.artifact.id);
    expect(blobA).not.toBeNull();
    expect(blobB).not.toBeNull();
    if (!blobA || !blobB) throw new Error("Blob ausente");
    expect(new Uint8Array(await blobA.arrayBuffer())).toEqual(new Uint8Array([1, 2, 3, 4]));
    expect(new Uint8Array(await blobB.arrayBuffer())).toEqual(new Uint8Array([5, 6, 7, 8, 9]));
    expect(importedA.artifact.hash).not.toBe(importedB.artifact.hash);
  });

  it("calcula hash SHA-256 hexadecimal real de 64 caracteres em create_text_revision", async () => {
    const port = new BrowserDocumentCorePort();
    const projectPath = "/meus-documentos/pasta-local";
    const file = new File(["Texto inicial"], "nota.txt", { type: "text/plain" });
    const staged = port.registerUploadedFile(file);
    const imported = await port.invoke("import_document", {
      projectPath,
      sourcePath: staged.path,
      mimeType: staged.mimeType,
    });

    const content = "Revisão consolidada NexoHub";
    const revision = await port.invoke("create_text_revision", {
      projectPath,
      documentId: imported.document.id,
      artifactId: imported.artifact.id,
      content,
    });

    expect(revision.artifact.hash).toMatch(/^[0-9a-f]{64}$/);
    const expectedBuffer = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(content));
    const expectedHex = Array.from(new Uint8Array(expectedBuffer))
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
    expect(revision.artifact.hash).toBe(expectedHex);
  });
});
