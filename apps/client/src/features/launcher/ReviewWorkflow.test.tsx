import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { BrowserDocumentCorePort } from "@/platform/browser-document-core";
import { runLauncherTool } from "@/platform/launcher-tool-runner";
import { DedicatedToolView } from "./DedicatedToolView";
import { launcherTools } from "./data";

const { reviewSpy } = vi.hoisted(() => ({
  reviewSpy: vi.fn(),
}));

// A inicialização WASM é validada no Chromium. Este teste cobre o contrato de edição/aplicação.
vi.mock("@/platform/browser-reviewer", async () => {
  const actual = await vi.importActual<typeof import("@/platform/browser-reviewer")>(
    "@/platform/browser-reviewer",
  );
  const { reviewText } = await import("@nexohub/domain");
  return {
    ...actual,
    performBrowserReview: async ({ text }: { text: string }) => {
      reviewSpy(text);
      return reviewText(text);
    },
  };
});

function openReview(text: string, upload = false) {
  const tool = launcherTools.find((tool) => tool.id === "text-review");
  if (!tool) throw new Error("Revisor ausente");
  const complete = vi.fn();
  const view = render(
    <DedicatedToolView
      tool={tool}
      documentCore={new BrowserDocumentCorePort()}
      onBack={vi.fn()}
      onOperationComplete={complete}
      initialFiles={upload ? [new File([text], "minuta.txt", { type: "text/plain" })] : undefined}
    />,
  );
  if (!upload) {
    const input = view.container.querySelector("#dedicated-tool-direct-textarea");
    if (!input) throw new Error("Entrada ausente");
    fireEvent.change(input, { target: { value: text } });
  }
  const editor = () => {
    const textarea = view.container.querySelector(".text-review-textarea");
    if (!textarea) throw new Error("Editor de revisão ausente");
    return textarea;
  };
  return { ...view, complete, editor };
}

describe("Revisão interativa no website", () => {
  it.each([false, true])("aguarda confirmação das sugestões (arquivo: %s)", async (upload) => {
    const { complete, editor } = openReview("Eu fasso isso.", upload);
    fireEvent.click(screen.getByRole("button", { name: /^Revisar Texto$/ }));
    await waitFor(() => expect(complete).toHaveBeenCalled(), { timeout: 10000 });
    expect(editor()).toHaveValue("Eu fasso isso.");
    fireEvent.click(screen.getByRole("button", { name: "Aplicar Todas as Correções" }));
    expect(editor()).toHaveValue("Eu faço isso.");
    expect(
      screen.queryByRole("button", { name: "Aplicar Todas as Correções" }),
    ).not.toBeInTheDocument();
  });

  it("atualiza as posições das sugestões após uma correção individual", () => {
    const { editor } = openReview("Eu fasso e fasso.");
    fireEvent.click(screen.getAllByRole("button", { name: /^Aplicar$/ })[0]);
    expect(editor()).toHaveValue("Eu faço e fasso.");
    fireEvent.click(screen.getByRole("button", { name: /^Aplicar$/ }));
    expect(editor()).toHaveValue("Eu faço e faço.");
  });

  it("invalida sugestões após edição manual e permite apagar todo o texto", () => {
    const { editor } = openReview("Eu fasso isso.");
    fireEvent.change(editor(), { target: { value: "" } });
    expect(editor()).toHaveValue("");
    expect(screen.queryByRole("button", { name: /^Aplicar$/ })).not.toBeInTheDocument();
  });

  it("delega download do texto revisado para documentCore.saveOutputFile e silencia cancelamento", async () => {
    const tool = launcherTools.find((candidate) => candidate.id === "text-review");
    if (!tool) throw new Error("Revisor ausente");
    const saveOutputFile = vi.fn().mockResolvedValue(false);
    const baseCore = new BrowserDocumentCorePort();
    const view = render(
      <DedicatedToolView
        tool={tool}
        documentCore={{
          supportedToolIds: baseCore.supportedToolIds,
          invoke: baseCore.invoke.bind(baseCore),
          saveOutputFile,
        }}
        onBack={vi.fn()}
        onOperationComplete={vi.fn()}
      />,
    );
    const input = view.container.querySelector("#dedicated-tool-direct-textarea");
    if (!input) throw new Error("Entrada ausente");
    fireEvent.change(input, { target: { value: "Texto revisado final." } });

    const editor = view.container.querySelector(".text-review-textarea");
    if (!editor) throw new Error("Editor de revisão ausente");
    fireEvent.change(editor, { target: { value: "Texto revisado final." } });

    fireEvent.click(screen.getByRole("button", { name: /Baixar Arquivo \.txt/i }));
    await waitFor(() => expect(saveOutputFile).toHaveBeenCalledOnce());
    expect(saveOutputFile.mock.calls[0]?.[0].fileName).toBe("documento_revisado.txt");
    expect(await saveOutputFile.mock.calls[0]?.[0].blob.text()).toBe("Texto revisado final.");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(editor).toHaveValue("Texto revisado final.");
  });

  it("usa o texto corrigido (reviewedText) ao clicar em Revisar Texto novamente (F14)", async () => {
    reviewSpy.mockClear();
    const { complete, editor } = openReview("Eu fasso isso hoje.");
    fireEvent.click(screen.getByRole("button", { name: /^Revisar Texto$/ }));
    await waitFor(() => expect(complete).toHaveBeenCalledTimes(1), { timeout: 10000 });

    fireEvent.click(screen.getByRole("button", { name: "Aplicar Todas as Correções" }));
    expect(editor()).toHaveValue("Eu faço isso hoje.");

    fireEvent.click(screen.getByRole("button", { name: /^Revisar Texto$/ }));
    await waitFor(() => expect(complete).toHaveBeenCalledTimes(2), { timeout: 10000 });
    expect(reviewSpy).toHaveBeenNthCalledWith(1, "Eu fasso isso hoje.");
    expect(reviewSpy).toHaveBeenNthCalledWith(2, "Eu faço isso hoje.");
  });

  it("encapsula CoreError genérico de review_text em ToolRunError amigável (F14)", async () => {
    const baseCore = new BrowserDocumentCorePort();
    const failingCore = {
      supportedToolIds: baseCore.supportedToolIds,
      invoke: vi.fn().mockRejectedValue({
        code: "INTERNAL_ERROR",
        message: "Java Exception in LanguageToolServer: stacktrace",
      }),
    };

    await expect(
      runLauncherTool(failingCore, "text-review", {
        files: [new File(["Texto para revisar."], "texto.txt", { type: "text/plain" })],
        splitMode: "interval",
        splitIntervals: [],
        mergeIntervals: false,
        selectedPages: [],
        pages: [],
        rotateAngle: 0,
        compressionLevel: "recommended",
        firstText: "Texto para revisar.",
        secondText: "",
      }),
    ).rejects.toMatchObject({
      name: "ToolRunError",
      code: "EXECUTION_FAILED",
      message: expect.stringContaining("Não foi possível processar o arquivo"),
    });
  });
});
