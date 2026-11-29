import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { BrowserDocumentCorePort } from "@/platform/browser-document-core";
import { SUMMARIZE_MODEL, type SummarizeWorkerResponse } from "@/platform/pdf-summarize-protocol";
import type { PdfSummaryResult, SummarizeWorkerLike } from "@/platform/pdf-summarizer";
import * as pdfSummarizer from "@/platform/pdf-summarizer";
import { DedicatedToolView } from "./DedicatedToolView";
import { launcherTools } from "./data";
import { PdfSummarizePanel } from "./PdfSummarizePanel";

const sampleResult: PdfSummaryResult = {
  summaryMarkdown:
    "## Pontos Principais\n- O contrato entra em vigor em 01/12/2026 [p. 1].\n- A multa por descumprimento é de 5% [p. 2].",
  citations: [
    { label: "[p. 1]", startPage: 1, endPage: 1 },
    { label: "[p. 2]", startPage: 2, endPage: 2 },
  ],
  mode: "executive",
  deviceUsed: "wasm",
  modelId: SUMMARIZE_MODEL.id,
  modelLicense: SUMMARIZE_MODEL.license,
  totalPages: 4,
  analyzedPages: 4,
  chunkCount: 2,
  wasTruncated: false,
  durationMs: 4120,
};

describe("PdfSummarizePanel", () => {
  it("exibe pré-requisitos de modelo/hardware e permite trocar o modo e iniciar resumo", () => {
    const onChangeMode = vi.fn();
    const onRunSummarize = vi.fn();

    render(
      <PdfSummarizePanel
        fileName="contrato_servicos.pdf"
        fileSizeBytes={152_400}
        pageCount={4}
        previewPage={1}
        mode="executive"
        isRunning={false}
        progress={null}
        result={null}
        errorCode={null}
        errorMessage={null}
        hardwareProfile={{
          hasWebGpu: false,
          recommendedDevice: "wasm",
          recommendedDtype: "q4",
          approxDownloadMb: 390,
          deviceMemoryGb: 2,
          lowMemoryWarning: true,
          cpuSlowWarning: true,
        }}
        onChangeMode={onChangeMode}
        onSelectPreviewPage={vi.fn()}
        onRunSummarize={onRunSummarize}
        onCancel={vi.fn()}
        onReset={vi.fn()}
      />,
    );

    expect(screen.getByText(/100% local/i)).toBeInTheDocument();
    expect(screen.getByText(/390 MB/i)).toBeInTheDocument();
    expect(screen.getByText(/abaixo de 4 GB/i)).toBeInTheDocument();

    fireEvent.click(screen.getByLabelText(/Obrigações e Datas/i));
    expect(onChangeMode).toHaveBeenCalledWith("obligations-dates");

    fireEvent.click(screen.getByRole("button", { name: /Resumir PDF localmente/i }));
    expect(onRunSummarize).toHaveBeenCalledTimes(1);
  });

  it("exibe barra de progresso com bytes baixados e permite cancelamento imediato", () => {
    const onCancel = vi.fn();

    render(
      <PdfSummarizePanel
        fileName="edital.pdf"
        fileSizeBytes={420_000}
        pageCount={8}
        previewPage={1}
        mode="executive"
        isRunning
        progress={{
          phase: "downloading",
          progress: 28,
          loadedBytes: 150 * 1024 * 1024,
          totalBytes: 390 * 1024 * 1024,
          device: "wasm",
        }}
        result={null}
        errorCode={null}
        errorMessage={null}
        onChangeMode={vi.fn()}
        onSelectPreviewPage={vi.fn()}
        onRunSummarize={vi.fn()}
        onCancel={onCancel}
        onReset={vi.fn()}
      />,
    );

    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "28");
    expect(screen.getByText(/150 MB/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Cancelar resumo/i }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("oferece encadeamento direto para OCR PDF quando recebe PDF escaneado sem texto", () => {
    const onGoToOcr = vi.fn();

    render(
      <PdfSummarizePanel
        fileName="digitalizado.pdf"
        fileSizeBytes={980_000}
        pageCount={2}
        previewPage={1}
        mode="executive"
        isRunning={false}
        progress={null}
        result={null}
        errorCode="SUMMARIZE_SCANNED_PDF_NO_TEXT"
        errorMessage="Sem texto selecionável."
        onChangeMode={vi.fn()}
        onSelectPreviewPage={vi.fn()}
        onRunSummarize={vi.fn()}
        onCancel={vi.fn()}
        onGoToOcr={onGoToOcr}
        onReset={vi.fn()}
      />,
    );

    expect(screen.getByText(/PDF sem texto selecionável detectado/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Abrir OCR PDF/i }));
    expect(onGoToOcr).toHaveBeenCalledTimes(1);
  });

  it("torna citações [p. X] clicáveis para navegar até a página correspondente da prévia", () => {
    const onSelectPreviewPage = vi.fn();

    render(
      <PdfSummarizePanel
        fileName="contrato_servicos.pdf"
        fileSizeBytes={152_400}
        pageCount={4}
        previewPage={1}
        mode="executive"
        isRunning={false}
        progress={null}
        result={sampleResult}
        errorCode={null}
        errorMessage={null}
        onChangeMode={vi.fn()}
        onSelectPreviewPage={onSelectPreviewPage}
        onRunSummarize={vi.fn()}
        onCancel={vi.fn()}
        onReset={vi.fn()}
      />,
    );

    const jumpBtn = screen.getByRole("button", { name: /Ir para a página 2 na prévia/i });
    fireEvent.click(jumpBtn);
    expect(onSelectPreviewPage).toHaveBeenCalledWith(2);

    expect(screen.getByRole("button", { name: /Baixar \.md/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Baixar \.txt/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Baixar \.pdf/i })).toBeInTheDocument();
  });

  describe("exportação via onSaveOutput", () => {
    afterEach(() => {
      vi.restoreAllMocks();
    });

    it("delega exportação .md, .txt e .pdf para onSaveOutput", async () => {
      const onSaveOutput = vi.fn().mockResolvedValue(true);

      render(
        <PdfSummarizePanel
          fileName="contrato_servicos.pdf"
          fileSizeBytes={152_400}
          pageCount={4}
          previewPage={1}
          mode="executive"
          isRunning={false}
          progress={null}
          result={sampleResult}
          errorCode={null}
          errorMessage={null}
          onChangeMode={vi.fn()}
          onSelectPreviewPage={vi.fn()}
          onRunSummarize={vi.fn()}
          onCancel={vi.fn()}
          onReset={vi.fn()}
          onSaveOutput={onSaveOutput}
        />,
      );

      fireEvent.click(screen.getByRole("button", { name: /Baixar \.md/i }));
      await waitFor(() => expect(onSaveOutput).toHaveBeenCalledTimes(1));
      expect(onSaveOutput.mock.calls[0]?.[0]).toBeInstanceOf(Blob);
      expect(onSaveOutput.mock.calls[0]?.[1]).toBe("contrato_servicos_resumo.md");

      fireEvent.click(screen.getByRole("button", { name: /Baixar \.txt/i }));
      await waitFor(() => expect(onSaveOutput).toHaveBeenCalledTimes(2));
      expect(onSaveOutput.mock.calls[1]?.[0]).toBeInstanceOf(Blob);
      expect(onSaveOutput.mock.calls[1]?.[1]).toBe("contrato_servicos_resumo.txt");

      fireEvent.click(screen.getByRole("button", { name: /Baixar \.pdf/i }));
      await waitFor(() => expect(onSaveOutput).toHaveBeenCalledTimes(3));
      expect(onSaveOutput.mock.calls[2]?.[0]).toBeInstanceOf(Blob);
      expect(onSaveOutput.mock.calls[2]?.[1]).toBe("contrato_servicos_resumo.pdf");
    });

    it("encerra silenciosamente quando onSaveOutput retorna false e mantém resumo em tela", async () => {
      const onSaveOutput = vi.fn().mockResolvedValue(false);

      render(
        <PdfSummarizePanel
          fileName="contrato_servicos.pdf"
          fileSizeBytes={152_400}
          pageCount={4}
          previewPage={1}
          mode="executive"
          isRunning={false}
          progress={null}
          result={sampleResult}
          errorCode={null}
          errorMessage={null}
          onChangeMode={vi.fn()}
          onSelectPreviewPage={vi.fn()}
          onRunSummarize={vi.fn()}
          onCancel={vi.fn()}
          onReset={vi.fn()}
          onSaveOutput={onSaveOutput}
        />,
      );

      fireEvent.click(screen.getByRole("button", { name: /Baixar \.pdf/i }));
      await waitFor(() => expect(onSaveOutput).toHaveBeenCalledOnce());

      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      expect(screen.getByTestId("pdf-summary-output")).toBeInTheDocument();
    });

    it("exibe alerta traduzido quando buildSummaryPdfBytes ou onSaveOutput falha", async () => {
      const onSaveOutput = vi.fn().mockRejectedValueOnce(new Error("DISK_FULL"));
      const pdfBytesSpy = vi
        .spyOn(pdfSummarizer, "buildSummaryPdfBytes")
        .mockRejectedValueOnce(new Error("PDF_BUILD_FAIL"));

      render(
        <PdfSummarizePanel
          fileName="contrato_servicos.pdf"
          fileSizeBytes={152_400}
          pageCount={4}
          previewPage={1}
          mode="executive"
          isRunning={false}
          progress={null}
          result={sampleResult}
          errorCode={null}
          errorMessage={null}
          onChangeMode={vi.fn()}
          onSelectPreviewPage={vi.fn()}
          onRunSummarize={vi.fn()}
          onCancel={vi.fn()}
          onReset={vi.fn()}
          onSaveOutput={onSaveOutput}
        />,
      );

      fireEvent.click(screen.getByRole("button", { name: /Baixar \.pdf/i }));
      expect(await screen.findByRole("alert")).toHaveTextContent(/Não foi possível/i);
      expect(pdfBytesSpy).toHaveBeenCalledOnce();
      expect(screen.getByTestId("pdf-summary-output")).toBeInTheDocument();

      fireEvent.click(screen.getByRole("button", { name: /Baixar \.txt/i }));
      expect(await screen.findByRole("alert")).toHaveTextContent(/Não foi possível/i);
      expect(onSaveOutput).toHaveBeenCalledOnce();
      expect(screen.getByTestId("pdf-summary-output")).toBeInTheDocument();
    });
  });

  describe("estado e sanitização de erro no ciclo de resumo (F15)", () => {
    afterEach(() => {
      vi.restoreAllMocks();
    });

    it("não vaza error.message técnico cru do worker em PdfSummarizeError", async () => {
      const makeFailingWorker = (triggerErrorEvent: boolean): SummarizeWorkerLike => {
        const messageListeners = new Set<(event: MessageEvent<SummarizeWorkerResponse>) => void>();
        const errorListeners = new Set<(event: ErrorEvent) => void>();
        const addEventListener: SummarizeWorkerLike["addEventListener"] = (
          type: "message" | "error",
          listener:
            | ((event: MessageEvent<SummarizeWorkerResponse>) => void)
            | ((event: ErrorEvent) => void),
        ) => {
          if (type === "message") {
            messageListeners.add(
              listener as (event: MessageEvent<SummarizeWorkerResponse>) => void,
            );
          } else {
            errorListeners.add(listener as (event: ErrorEvent) => void);
          }
        };
        const removeEventListener: SummarizeWorkerLike["removeEventListener"] = (
          type: "message" | "error",
          listener:
            | ((event: MessageEvent<SummarizeWorkerResponse>) => void)
            | ((event: ErrorEvent) => void),
        ) => {
          if (type === "message") {
            messageListeners.delete(
              listener as (event: MessageEvent<SummarizeWorkerResponse>) => void,
            );
          } else {
            errorListeners.delete(listener as (event: ErrorEvent) => void);
          }
        };
        return {
          addEventListener,
          removeEventListener,
          terminate() {},
          postMessage(req) {
            queueMicrotask(() => {
              if (triggerErrorEvent) {
                for (const l of errorListeners) {
                  l({
                    message: "Uncaught WebGPU adapter lost at onnxruntime.wasm:123",
                  } as ErrorEvent);
                }
              } else {
                for (const l of messageListeners) {
                  l({
                    data: {
                      type: "error",
                      requestId: req.requestId,
                      code: "SUMMARIZE_RUNTIME_FAILED",
                      message: "ONNX Runtime internal panic: 0xdeadbeef",
                    },
                  } as MessageEvent<SummarizeWorkerResponse>);
                }
              }
            });
          },
        };
      };

      const extractPages = async () => ({
        pageCount: 1,
        pages: [
          {
            pageNumber: 1,
            text: "Texto jurídico completo com mais de quarenta caracteres para habilitar sumarização.",
          },
        ],
      });
      const hardwareProbe = async () => pdfSummarizer.preflightSummarizeHardware({});

      await expect(
        pdfSummarizer.summarizePdfDocument({
          pdfBytes: new Uint8Array([0x25, 0x50, 0x44, 0x46]),
          mode: "executive",
          extractPages,
          hardwareProbe,
          workerFactory: () => makeFailingWorker(false),
        }),
      ).rejects.toSatisfy((err: unknown) => {
        return (
          err instanceof pdfSummarizer.PdfSummarizeError &&
          !err.message.includes("0xdeadbeef") &&
          !err.message.includes("ONNX Runtime")
        );
      });

      await expect(
        pdfSummarizer.summarizePdfDocument({
          pdfBytes: new Uint8Array([0x25, 0x50, 0x44, 0x46]),
          mode: "executive",
          extractPages,
          hardwareProbe,
          workerFactory: () => makeFailingWorker(true),
        }),
      ).rejects.toSatisfy((err: unknown) => {
        return (
          err instanceof pdfSummarizer.PdfSummarizeError &&
          !err.message.includes("WebGPU adapter lost") &&
          !err.message.includes("onnxruntime.wasm")
        );
      });
    });

    it("limpa o resultado anterior imediatamente ao iniciar 2ª execução e mantém null se falhar", async () => {
      const tool = launcherTools.find((t) => t.id === "pdf-summarize");
      if (!tool) throw new Error("Ferramenta pdf-summarize ausente");

      let rejectSecond: (err: Error) => void = () => {};
      const secondRunPromise = new Promise<PdfSummaryResult>((_, reject) => {
        rejectSecond = reject;
      });

      const summarizeSpy = vi
        .spyOn(pdfSummarizer, "summarizePdfDocument")
        .mockResolvedValueOnce(sampleResult)
        .mockReturnValueOnce(secondRunPromise);

      const file = new File(["%PDF-1.4\n"], "contrato.pdf", { type: "application/pdf" });
      render(
        <DedicatedToolView
          tool={tool}
          documentCore={new BrowserDocumentCorePort()}
          onBack={vi.fn()}
          initialFiles={[file]}
        />,
      );

      fireEvent.click(screen.getByRole("button", { name: /Resumir PDF/i }));
      expect(await screen.findByTestId("pdf-summary-output")).toBeInTheDocument();

      fireEvent.click(screen.getByRole("button", { name: /Gerar novo resumo/i }));
      await waitFor(() => expect(summarizeSpy).toHaveBeenCalledTimes(2));
      expect(screen.queryByTestId("pdf-summary-output")).not.toBeInTheDocument();

      await act(async () => {
        rejectSecond(
          new pdfSummarizer.PdfSummarizeError(
            "SUMMARIZE_RUNTIME_FAILED",
            "Não foi possível concluir o resumo local neste dispositivo.",
          ),
        );
        await secondRunPromise.catch(() => {});
      });

      expect(screen.queryByTestId("pdf-summary-output")).not.toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent(
        "Não foi possível concluir o resumo local neste dispositivo.",
      );
    });
  });
});
