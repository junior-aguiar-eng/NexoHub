import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { type SplitInterval, SplitPdfPanel } from "./SplitPdfPanel";

function Harness({ merged = false }: { merged?: boolean }) {
  const [intervals, setIntervals] = useState<SplitInterval[]>([
    { id: "original", start: 1, end: 5 },
  ]);
  const [merge, setMerge] = useState(merged);
  const [mode, setMode] = useState<"interval" | "pages">("interval");
  return (
    <>
      <SplitPdfPanel
        totalPages={5}
        fileName="original.pdf"
        intervals={intervals}
        mergeIntervals={merge}
        splitMode={mode}
        selectedPageNumbers={[]}
        onIntervalsChange={setIntervals}
        onMergeIntervalsChange={setMerge}
        onSplitModeChange={setMode}
        onSelectedPageNumbersChange={() => {}}
      />
      <output aria-label="Intervalos de saída">
        {JSON.stringify(intervals.map(({ start, end }) => [start, end]))}
      </output>
      <output aria-label="Mesclar intervalos">{String(merge)}</output>
    </>
  );
}

function chooseFixed() {
  fireEvent.click(screen.getByRole("button", { name: "Fixo" }));
}

describe("SplitPdfPanel", () => {
  it("gera partes de uma página ao ativar o intervalo fixo padrão", () => {
    render(<Harness />);
    chooseFixed();
    expect(screen.getByLabelText("Intervalos de saída")).toHaveTextContent(
      "[[1,1],[2,2],[3,3],[4,4],[5,5]]",
    );
  });

  it("desativa a junção oculta para produzir arquivos separados no modo fixo", () => {
    render(<Harness merged />);
    chooseFixed();
    expect(screen.getByLabelText("Mesclar intervalos")).toHaveTextContent("false");
  });

  it("divide em blocos e preserva o último intervalo incompleto", () => {
    render(<Harness />);
    chooseFixed();
    fireEvent.change(screen.getByLabelText("Dividir a cada:"), { target: { value: "2" } });
    expect(screen.getByLabelText("Intervalos de saída")).toHaveTextContent("[[1,2],[3,4],[5,5]]");
    expect(screen.getByLabelText("Dividir a cada:")).toHaveValue(2);
  });

  it("reaplica o tamanho fixo escolhido depois de editar intervalos personalizados", () => {
    render(<Harness />);
    chooseFixed();
    fireEvent.change(screen.getByLabelText("Dividir a cada:"), { target: { value: "2" } });
    fireEvent.click(screen.getByRole("button", { name: "Personalizado" }));
    fireEvent.change(screen.getAllByLabelText("para")[0], { target: { value: "1" } });
    chooseFixed();
    expect(screen.getByLabelText("Intervalos de saída")).toHaveTextContent("[[1,2],[3,4],[5,5]]");
  });

  it("exibe miniaturas distintas por página do intervalo a partir de pageThumbnails (F16)", () => {
    render(
      <SplitPdfPanel
        totalPages={4}
        fileName="quatro.pdf"
        firstPageThumb="data:first"
        lastPageThumb="data:last"
        pageThumbnails={["data:1", "data:2", "data:3", "data:4"]}
        intervals={[{ id: "i1", start: 2, end: 3 }]}
        mergeIntervals={false}
        splitMode="interval"
        selectedPageNumbers={[]}
        onIntervalsChange={() => {}}
        onMergeIntervalsChange={() => {}}
        onSplitModeChange={() => {}}
        onSelectedPageNumbersChange={() => {}}
      />,
    );

    const imgs = screen.getAllByRole("img");
    expect(imgs).toHaveLength(2);
    expect(imgs[0]).toHaveAttribute("src", "data:2");
    expect(imgs[1]).toHaveAttribute("src", "data:3");
  });

  it("ajusta end >= start e start <= end para impedir intervalo invertido (F16)", () => {
    function CustomHarness() {
      const [intervals, setIntervals] = useState<SplitInterval[]>([{ id: "i1", start: 1, end: 2 }]);
      return (
        <>
          <SplitPdfPanel
            totalPages={5}
            fileName="cinco.pdf"
            intervals={intervals}
            mergeIntervals={false}
            splitMode="interval"
            selectedPageNumbers={[]}
            onIntervalsChange={setIntervals}
            onMergeIntervalsChange={() => {}}
            onSplitModeChange={() => {}}
            onSelectedPageNumbersChange={() => {}}
          />
          <output aria-label="Intervalos ajustados">
            {JSON.stringify(intervals.map(({ start, end }) => [start, end]))}
          </output>
        </>
      );
    }

    render(<CustomHarness />);
    fireEvent.change(screen.getByLabelText("a partir da página"), { target: { value: "4" } });
    expect(screen.getByLabelText("Intervalos ajustados")).toHaveTextContent("[[4,4]]");

    fireEvent.change(screen.getByLabelText("para"), { target: { value: "2" } });
    expect(screen.getByLabelText("Intervalos ajustados")).toHaveTextContent("[[2,2]]");
  });

  it("exibe fallback e chama onPreviewPageChange quando página > 48 não está em pageThumbnails (F16)", () => {
    const onPreviewPageChange = vi.fn();
    render(
      <SplitPdfPanel
        totalPages={60}
        fileName="longo.pdf"
        firstPageThumb="data:1"
        lastPageThumb="data:60"
        pageThumbnails={Array.from({ length: 48 }, (_, i) => `data:${i + 1}`)}
        onPreviewPageChange={onPreviewPageChange}
        intervals={[{ id: "i1", start: 49, end: 52 }]}
        mergeIntervals={false}
        splitMode="interval"
        selectedPageNumbers={[]}
        onIntervalsChange={() => {}}
        onMergeIntervalsChange={() => {}}
        onSplitModeChange={() => {}}
        onSelectedPageNumbersChange={() => {}}
      />,
    );

    expect(screen.getByText("Pág. 49")).toBeInTheDocument();
    expect(screen.getByText("Pág. 52")).toBeInTheDocument();
    expect(onPreviewPageChange).toHaveBeenCalledWith(49);
    expect(onPreviewPageChange).toHaveBeenCalledWith(52);
  });

  it("solicita onPreviewPageChange(totalPages) no intervalo [1, totalPages] quando lastPageThumb está vazio", () => {
    const onPreviewPageChange = vi.fn();
    render(
      <SplitPdfPanel
        totalPages={60}
        fileName="longo.pdf"
        firstPageThumb="data:1"
        lastPageThumb=""
        pageThumbnails={Array.from({ length: 48 }, (_, i) => `data:${i + 1}`)}
        onPreviewPageChange={onPreviewPageChange}
        intervals={[{ id: "i1", start: 1, end: 60 }]}
        mergeIntervals={false}
        splitMode="interval"
        selectedPageNumbers={[]}
        onIntervalsChange={() => {}}
        onMergeIntervalsChange={() => {}}
        onSplitModeChange={() => {}}
        onSelectedPageNumbersChange={() => {}}
      />,
    );

    expect(screen.getByAltText("Página 1")).toHaveAttribute("src", "data:1");
    expect(screen.getByText("Pág. 60")).toBeInTheDocument();
    expect(onPreviewPageChange).toHaveBeenCalledWith(60);
  });
});
