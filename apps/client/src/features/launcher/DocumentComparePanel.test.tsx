import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import * as documentReader from "@/platform/document-reader";
import { DocumentComparePanel } from "./DocumentComparePanel";

describe("DocumentComparePanel - Comparador de 2 a 3 Documentos", () => {
  it("mostra erro de leitura ao selecionar DOCX inválido na coluna", async () => {
    const { container } = render(<DocumentComparePanel doc1Text="" doc2Text="" />);
    const input = container.querySelector('input[type="file"]');
    if (!input) throw new Error("Seletor ausente");
    fireEvent.change(input, { target: { files: [new File(["inválido"], "invalido.docx")] } });
    expect(await screen.findByRole("alert")).toHaveTextContent(/Não foi possível ler o DOCX/);
  });
  it("calcula adições e remoções reais entre os dois documentos", () => {
    render(
      <DocumentComparePanel
        doc1Text={"Linha 1\nLinha 2 Antiga\nLinha 3"}
        doc2Text={"Linha 1\nLinha 2 Nova\nLinha 3\nLinha 4 Extra"}
      />,
    );

    expect(screen.getByText(/Quadro Comparativo de Documentos/i)).toBeInTheDocument();
    expect(screen.getByText(/Adições/i)).toBeInTheDocument();
    expect(screen.getByText(/Remoções/i)).toBeInTheDocument();

    // +2 adições ("Linha 2 Nova", "Linha 4 Extra") e -1 remoção ("Linha 2 Antiga")
    expect(screen.getByText("+2")).toBeInTheDocument();
    expect(screen.getByText("-1")).toBeInTheDocument();
  });

  it("permite alternar para modo unificado e exibe as linhas coloridas", () => {
    const { container } = render(<DocumentComparePanel doc1Text="Texto A" doc2Text="Texto B" />);

    const unifiedBtn = screen.getByRole("button", { name: /Unificado/i });
    fireEvent.click(unifiedBtn);

    expect(container.querySelector(".doc-compare-diff-line--added")).toBeInTheDocument();
    expect(container.querySelector(".doc-compare-diff-line--removed")).toBeInTheDocument();
  });

  it("permite adicionar um 3º documento ao quadro", () => {
    const onToggleDoc3 = vi.fn();
    render(
      <DocumentComparePanel
        doc1Text="Versão 1"
        doc2Text="Versão 2"
        showDoc3={false}
        onToggleDoc3={onToggleDoc3}
      />,
    );

    const add3Btn = screen.getByRole("button", { name: /Adicionar 3º Documento/i });
    fireEvent.click(add3Btn);

    expect(onToggleDoc3).toHaveBeenCalledWith(true);
  });

  it("renderiza linhas alinhadas lado a lado e destaca palavras alteradas", () => {
    const { container } = render(
      <DocumentComparePanel
        doc1Text="Contrato de prestação de serviços de advocacia"
        doc2Text="Contrato de prestação de serviços de consultoria"
      />,
    );

    // Deve estar no modo de visualização de diferenças por padrão quando há textos
    expect(container.querySelector(".doc-compare-side-diff-board")).toBeInTheDocument();
    expect(container.querySelector(".doc-compare-side-diff-row")).toBeInTheDocument();

    // Palavras alteradas devem estar marcadas
    expect(container.querySelector(".doc-word--deleted")).toHaveTextContent("advocacia");
    expect(container.querySelector(".doc-word--added")).toHaveTextContent("consultoria");

    // Badge de similaridade deve estar presente
    expect(screen.getByText(/Similaridade/i)).toBeInTheDocument();
  });

  it("permite alternar para modo de edição de texto", () => {
    const { container } = render(
      <DocumentComparePanel doc1Text="Texto inicial" doc2Text="Texto alterado" />,
    );

    const editBtn = screen.getByRole("button", { name: /Editar \/ Digitar/i });
    fireEvent.click(editBtn);

    expect(container.querySelector(".doc-compare-textarea")).toBeInTheDocument();
  });

  it("aceita .docx nos 3 inputs de arquivo (F17)", () => {
    const { container } = render(<DocumentComparePanel doc1Text="" doc2Text="" showDoc3 />);
    const inputs = Array.from(container.querySelectorAll('input[type="file"]'));
    expect(inputs).toHaveLength(3);
    for (const input of inputs) {
      expect(input.getAttribute("accept")).toContain(".docx");
    }
  });

  it("ignora leitura lenta obsoleta quando uma nova leitura rápida completa antes no mesmo slot (F17)", async () => {
    let resolveSlow: (val: string) => void = () => {};
    let resolveFast: (val: string) => void = () => {};
    const slowPromise = new Promise<string>((resolve) => {
      resolveSlow = resolve;
    });
    const fastPromise = new Promise<string>((resolve) => {
      resolveFast = resolve;
    });
    const readSpy = vi
      .spyOn(documentReader, "readDocumentText")
      .mockReturnValueOnce(slowPromise)
      .mockReturnValueOnce(fastPromise);

    try {
      const onDoc1TextChange = vi.fn();
      const onDoc1NameChange = vi.fn();
      const { container } = render(
        <DocumentComparePanel
          doc1Text=""
          doc2Text=""
          onDoc1TextChange={onDoc1TextChange}
          onDoc1NameChange={onDoc1NameChange}
        />,
      );
      const input1 = container.querySelectorAll('input[type="file"]')[0];
      fireEvent.change(input1, { target: { files: [new File(["a"], "lento.txt")] } });
      fireEvent.change(input1, { target: { files: [new File(["b"], "rapido.txt")] } });

      await act(async () => {
        resolveFast("Conteúdo rápido final");
        await fastPromise;
      });
      await act(async () => {
        resolveSlow("Conteúdo lento obsoleto");
        await slowPromise;
      });

      expect(onDoc1TextChange).toHaveBeenCalledTimes(1);
      expect(onDoc1TextChange).toHaveBeenCalledWith("Conteúdo rápido final");
      expect(onDoc1NameChange).toHaveBeenCalledTimes(1);
      expect(onDoc1NameChange).toHaveBeenCalledWith("rapido.txt");
    } finally {
      readSpy.mockRestore();
    }
  });

  it("limpa texto, nome e showDoc3 ao remover/limpar arquivo (F17)", () => {
    function CompareHarness() {
      const [doc1Text, setDoc1Text] = useState("Texto 1");
      const [doc1Name, setDoc1Name] = useState("a.txt");
      const [doc2Text, setDoc2Text] = useState("Texto 2");
      const [doc2Name, setDoc2Name] = useState("b.txt");
      const [doc3Text, setDoc3Text] = useState("Texto 3");
      const [doc3Name, setDoc3Name] = useState("c.txt");
      const [showDoc3, setShowDoc3] = useState(true);
      return (
        <>
          <DocumentComparePanel
            doc1Text={doc1Text}
            doc1Name={doc1Name}
            onDoc1TextChange={setDoc1Text}
            onDoc1NameChange={setDoc1Name}
            doc2Text={doc2Text}
            doc2Name={doc2Name}
            onDoc2TextChange={setDoc2Text}
            onDoc2NameChange={setDoc2Name}
            doc3Text={doc3Text}
            doc3Name={doc3Name}
            onDoc3TextChange={setDoc3Text}
            onDoc3NameChange={setDoc3Name}
            showDoc3={showDoc3}
            onToggleDoc3={setShowDoc3}
          />
          <output aria-label="Estado">
            {JSON.stringify({
              doc1Text,
              doc2Text,
              doc3Text,
              showDoc3,
              doc1Name,
              doc2Name,
              doc3Name,
            })}
          </output>
        </>
      );
    }

    render(<CompareHarness />);
    fireEvent.click(screen.getByRole("button", { name: /Remover 3º Doc/i }));
    expect(screen.getByLabelText("Estado")).toHaveTextContent('"doc3Text":""');
    expect(screen.getByLabelText("Estado")).toHaveTextContent('"showDoc3":false');

    fireEvent.click(screen.getByRole("button", { name: /Editar \/ Digitar/i }));
    const clearButtons = screen.getAllByRole("button", { name: /^Limpar$/i });
    fireEvent.click(clearButtons[0]);
    fireEvent.click(clearButtons[1]);
    expect(screen.getByLabelText("Estado")).toHaveTextContent('"doc1Text":""');
    expect(screen.getByLabelText("Estado")).toHaveTextContent('"doc2Text":""');
    expect(screen.getByLabelText("Estado")).toHaveTextContent(
      '"doc1Name":"Documento 1 (Original)"',
    );
    expect(screen.getByLabelText("Estado")).toHaveTextContent(
      '"doc2Name":"Documento 2 (Alterado)"',
    );
  });
});

it("exibe limite de comparação sem sugerir documentos idênticos ou permitir exportação", () => {
  const { container, rerender } = render(
    <DocumentComparePanel
      doc1Text={"linha\n".repeat(10_001)}
      doc2Text="Outro texto"
      onExportDiff={vi.fn()}
    />,
  );
  expect(screen.getByRole("alert")).toHaveTextContent("10.000 linhas");
  expect(container.querySelector(".doc-compare-stats-bar")).not.toBeInTheDocument();
  expect(container.querySelector(".doc-compare-identical-badge")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Exportar/i })).toBeDisabled();
  rerender(<DocumentComparePanel doc1Text="Original" doc2Text="Alterado" onExportDiff={vi.fn()} />);
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Exportar/i })).toBeEnabled();
});
