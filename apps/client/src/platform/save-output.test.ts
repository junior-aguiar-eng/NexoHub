import { afterEach, describe, expect, it, vi } from "vitest";
import { saveOrDownloadBlob } from "./save-output";

describe("saveOrDownloadBlob", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("invoca saveOutputFile quando disponível e não insere <a download> no DOM", async () => {
    const saveOutputFile = vi.fn().mockResolvedValue(true);
    const appendSpy = vi.spyOn(document.body, "appendChild");
    const createElementSpy = vi.spyOn(document, "createElement");
    const blob = new Blob(["conteúdo"], { type: "text/plain;charset=utf-8" });

    const saved = await saveOrDownloadBlob(saveOutputFile, blob, "resumo.txt");

    expect(saved).toBe(true);
    expect(saveOutputFile).toHaveBeenCalledOnce();
    expect(saveOutputFile).toHaveBeenCalledWith({ blob, fileName: "resumo.txt" });
    expect(createElementSpy).not.toHaveBeenCalledWith("a");
    expect(appendSpy).not.toHaveBeenCalled();
  });

  it("resolve false silenciosamente sem lançar erro quando usuário cancela o diálogo nativo", async () => {
    const saveOutputFile = vi.fn().mockResolvedValue(false);
    const createElementSpy = vi.spyOn(document, "createElement");
    const blob = new Blob(["conteúdo"], { type: "text/markdown;charset=utf-8" });

    const saved = await saveOrDownloadBlob(saveOutputFile, blob, "resumo.md");

    expect(saved).toBe(false);
    expect(saveOutputFile).toHaveBeenCalledOnce();
    expect(createElementSpy).not.toHaveBeenCalledWith("a");
  });

  it("usa fallback <a download> apenas quando saveOutputFile é undefined", async () => {
    const createObjectURL = vi.fn(() => "blob:fallback");
    const revokeObjectURL = vi.fn();
    vi.stubGlobal("URL", Object.assign(URL, { createObjectURL, revokeObjectURL }));
    const clickSpy = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    const blob = new Blob(["fallback"], { type: "text/plain;charset=utf-8" });

    const saved = await saveOrDownloadBlob(undefined, blob, "saida.txt");

    expect(saved).toBe(true);
    expect(createObjectURL).toHaveBeenCalledWith(blob);
    expect(clickSpy).toHaveBeenCalledOnce();
    expect(document.querySelector("a[download]")).toBeNull();
  });
});
