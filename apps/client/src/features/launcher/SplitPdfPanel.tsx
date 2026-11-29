import { Check, Plus, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { translate } from "@/i18n";
import { LazyPageThumbnail } from "./LazyPageThumbnail";

export type SplitInterval = {
  id: string;
  start: number;
  end: number;
};

type SplitPdfPanelProps = {
  totalPages: number;
  fileName: string;
  firstPageThumb?: string;
  lastPageThumb?: string;
  pageThumbnails?: readonly string[];
  onPreviewPageChange?: (page: number) => void;
  intervals: SplitInterval[];
  mergeIntervals: boolean;
  splitMode: "interval" | "pages";
  selectedPageNumbers: number[];
  onIntervalsChange: (intervals: SplitInterval[]) => void;
  onMergeIntervalsChange: (merge: boolean) => void;
  onSplitModeChange: (mode: "interval" | "pages") => void;
  onSelectedPageNumbersChange: (pages: number[]) => void;
};

export function SplitPdfPanel({
  totalPages,
  firstPageThumb,
  lastPageThumb,
  pageThumbnails = [],
  onPreviewPageChange,
  intervals,
  mergeIntervals,
  splitMode,
  selectedPageNumbers,
  onIntervalsChange,
  onMergeIntervalsChange,
  onSplitModeChange,
  onSelectedPageNumbersChange,
}: SplitPdfPanelProps) {
  const [intervalType, setIntervalType] = useState<"custom" | "fixed">("custom");
  const [fixedPageCount, setFixedPageCount] = useState<number>(1);

  function applyFixedIntervals(value: number) {
    const count = Math.max(1, Math.min(Math.trunc(value) || 1, totalPages));
    setFixedPageCount(count);
    const generated: SplitInterval[] = [];
    for (let start = 1; start <= totalPages; start += count) {
      generated.push({
        id: `fix-${start}`,
        start,
        end: Math.min(start + count - 1, totalPages),
      });
    }
    onIntervalsChange(generated);
    onMergeIntervalsChange(false);
  }

  function handleAddInterval() {
    const last = intervals[intervals.length - 1];
    const nextStart = last ? Math.min(last.end + 1, totalPages) : 1;
    const nextEnd = totalPages;
    const newInterval: SplitInterval = {
      id: `interval-${Date.now()}`,
      start: nextStart,
      end: nextEnd,
    };
    onIntervalsChange([...intervals, newInterval]);
  }

  function handleRemoveInterval(id: string) {
    if (intervals.length <= 1) return;
    onIntervalsChange(intervals.filter((i) => i.id !== id));
  }

  function resolveIntervalThumb(page: number): string | undefined {
    const pageThumb = pageThumbnails[page - 1];
    if (pageThumb) return pageThumb;
    if (page === 1 && firstPageThumb) return firstPageThumb;
    if (page === totalPages && lastPageThumb) return lastPageThumb;
    return undefined;
  }

  useEffect(() => {
    if (splitMode !== "interval" || !onPreviewPageChange) return;
    const requested = new Set<number>();
    for (const interval of intervals) {
      for (const page of [interval.start, interval.end]) {
        if (page < 1 || page > totalPages || requested.has(page)) continue;
        const hasThumb = Boolean(
          pageThumbnails[page - 1] ||
            (page === 1 && firstPageThumb) ||
            (page === totalPages && lastPageThumb),
        );
        if (!hasThumb) {
          requested.add(page);
          onPreviewPageChange(page);
        }
      }
    }
  }, [
    splitMode,
    intervals,
    totalPages,
    pageThumbnails,
    firstPageThumb,
    lastPageThumb,
    onPreviewPageChange,
  ]);

  function handleUpdateInterval(id: string, field: "start" | "end", value: number) {
    const clamped = Math.max(1, Math.min(value, totalPages));
    onIntervalsChange(
      intervals.map((item) => {
        if (item.id !== id) return item;
        if (field === "start") {
          return {
            ...item,
            start: clamped,
            end: Math.max(clamped, item.end),
          };
        }
        return {
          ...item,
          start: Math.min(clamped, item.start),
          end: clamped,
        };
      }),
    );
  }

  return (
    <div className="ilovepdf-split-container" data-workspace-panel>
      {/* Área Central de Visualização dos Intervalos */}
      <div className="ilovepdf-split-preview-area" data-workspace-part="document">
        {splitMode === "interval" ? (
          <div className="ilovepdf-interval-cards-flow">
            {intervals.map((interval, idx) => {
              const startThumb = resolveIntervalThumb(interval.start);
              const endThumb = resolveIntervalThumb(interval.end);
              return (
                <div key={interval.id} className="ilovepdf-interval-card">
                  <div className="ilovepdf-interval-card-header">
                    <span className="ilovepdf-interval-card-title">
                      {translate("workspace.split.interval")} {idx + 1}
                    </span>
                    {intervals.length > 1 && (
                      <button
                        type="button"
                        className="ilovepdf-interval-card-delete"
                        onClick={() => handleRemoveInterval(interval.id)}
                        title={translate("workspace.split.removeInterval")}
                      >
                        <Trash2 size={14} />
                      </button>
                    )}
                  </div>

                  <div className="ilovepdf-interval-card-body">
                    {/* Página Inicial */}
                    <div className="ilovepdf-page-thumb-box">
                      {startThumb ? (
                        <img
                          src={startThumb}
                          alt={translate("common.pagePreview").replace(
                            "{page}",
                            String(interval.start),
                          )}
                          className="ilovepdf-page-thumb-img"
                        />
                      ) : (
                        <div className="ilovepdf-page-thumb-fallback">
                          {translate("common.pageShort").replace("{page}", String(interval.start))}
                        </div>
                      )}
                      <span className="ilovepdf-page-number-tag">{interval.start}</span>
                    </div>

                    {interval.start !== interval.end && (
                      <>
                        <div className="ilovepdf-interval-dots">...</div>

                        {/* Página Final */}
                        <div className="ilovepdf-page-thumb-box">
                          {endThumb ? (
                            <img
                              src={endThumb}
                              alt={translate("common.pagePreview").replace(
                                "{page}",
                                String(interval.end),
                              )}
                              className="ilovepdf-page-thumb-img"
                            />
                          ) : (
                            <div className="ilovepdf-page-thumb-fallback">
                              {translate("common.pageShort").replace(
                                "{page}",
                                String(interval.end),
                              )}
                            </div>
                          )}
                          <span className="ilovepdf-page-number-tag">{interval.end}</span>
                        </div>
                      </>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          <div className="ilovepdf-pages-extract-preview">
            <div className="ilovepdf-pages-selection-summary">
              <strong>{selectedPageNumbers.length}</strong>{" "}
              {translate("workspace.split.pagesSummaryPrefix").replace(
                "{total}",
                String(totalPages),
              )}
            </div>
            <div className="ilovepdf-pages-mini-grid">
              {Array.from({ length: totalPages }, (_, i) => i + 1).map((pageNum) => {
                const isSelected = selectedPageNumbers.includes(pageNum);
                const thumbSrc = pageThumbnails[pageNum - 1];
                return (
                  <button
                    key={pageNum}
                    type="button"
                    className={`ilovepdf-page-mini-card ${isSelected ? "ilovepdf-page-mini-card--selected" : ""}`}
                    onClick={() => {
                      if (isSelected) {
                        onSelectedPageNumbersChange(
                          selectedPageNumbers.filter((p) => p !== pageNum),
                        );
                      } else {
                        onSelectedPageNumbersChange([...selectedPageNumbers, pageNum]);
                      }
                    }}
                  >
                    <div className="ilovepdf-page-mini-header">
                      <span>
                        {translate("common.pageShort").replace("{page}", String(pageNum))}
                      </span>
                      {isSelected && <Check size={12} />}
                    </div>
                    <div className="ilovepdf-page-mini-thumb">
                      <LazyPageThumbnail
                        src={thumbSrc}
                        pageNumber={pageNum}
                        onRequest={onPreviewPageChange}
                        alt={translate("common.pageGridThumbnailAlt").replace(
                          "{page}",
                          String(pageNum),
                        )}
                        className="ilovepdf-page-mini-img"
                      />
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>

      {/* Painel Lateral Direito de Configuração (Estilo iLovePDF) */}
      <aside className="ilovepdf-split-options-sidebar" data-workspace-part="options">
        {/* Abas Superiores de Modo */}
        <div className="ilovepdf-split-mode-tabs">
          <button
            type="button"
            className={`ilovepdf-split-tab ${splitMode === "interval" ? "ilovepdf-split-tab--active" : ""}`}
            onClick={() => onSplitModeChange("interval")}
          >
            {translate("workspace.split.modeInterval")}
          </button>
          <button
            type="button"
            className={`ilovepdf-split-tab ${splitMode === "pages" ? "ilovepdf-split-tab--active" : ""}`}
            onClick={() => onSplitModeChange("pages")}
          >
            {translate("workspace.split.modePages")}
          </button>
        </div>

        {splitMode === "interval" && (
          <div className="ilovepdf-split-interval-controls">
            <span className="ilovepdf-control-label">
              {translate("workspace.split.intervalModeLabel")}
            </span>
            <div className="ilovepdf-btn-toggle-group">
              <button
                type="button"
                className={`ilovepdf-toggle-btn ${intervalType === "custom" ? "ilovepdf-toggle-btn--active" : ""}`}
                onClick={() => setIntervalType("custom")}
              >
                {translate("workspace.split.typeCustom")}
              </button>
              <button
                type="button"
                className={`ilovepdf-toggle-btn ${intervalType === "fixed" ? "ilovepdf-toggle-btn--active" : ""}`}
                onClick={() => {
                  setIntervalType("fixed");
                  applyFixedIntervals(fixedPageCount);
                }}
              >
                {translate("workspace.split.typeFixed")}
              </button>
            </div>

            {intervalType === "custom" ? (
              <div className="ilovepdf-interval-inputs-list">
                {intervals.map((interval, index) => (
                  <div key={interval.id} className="ilovepdf-interval-input-row">
                    <span className="ilovepdf-interval-row-title">
                      {translate("workspace.split.interval")} {index + 1}
                    </span>
                    <div className="ilovepdf-range-input-fields">
                      <div className="ilovepdf-range-field">
                        <label htmlFor={`split-start-${interval.id}`}>
                          {translate("workspace.split.fromPage")}
                        </label>
                        <input
                          id={`split-start-${interval.id}`}
                          type="number"
                          min={1}
                          max={totalPages}
                          value={interval.start}
                          onChange={(e) =>
                            handleUpdateInterval(
                              interval.id,
                              "start",
                              parseInt(e.target.value, 10) || 1,
                            )
                          }
                        />
                      </div>
                      <div className="ilovepdf-range-field">
                        <label htmlFor={`split-end-${interval.id}`}>
                          {translate("workspace.split.toPage")}
                        </label>
                        <input
                          id={`split-end-${interval.id}`}
                          type="number"
                          min={1}
                          max={totalPages}
                          value={interval.end}
                          onChange={(e) =>
                            handleUpdateInterval(
                              interval.id,
                              "end",
                              parseInt(e.target.value, 10) || totalPages,
                            )
                          }
                        />
                      </div>
                    </div>
                  </div>
                ))}

                <button
                  type="button"
                  className="ilovepdf-add-interval-btn"
                  onClick={handleAddInterval}
                >
                  <Plus size={16} />
                  <span>{translate("workspace.split.addInterval")}</span>
                </button>

                <label className="ilovepdf-checkbox-label">
                  <input
                    type="checkbox"
                    checked={mergeIntervals}
                    onChange={(e) => onMergeIntervalsChange(e.target.checked)}
                  />
                  <span>{translate("workspace.split.mergeAll")}</span>
                </label>
              </div>
            ) : (
              <div className="ilovepdf-fixed-split-box">
                <label htmlFor="ilovepdf-fixed-split-input" className="ilovepdf-control-label">
                  {translate("workspace.split.splitEveryLabel")}
                </label>
                <div className="ilovepdf-fixed-split-input-wrapper">
                  <input
                    id="ilovepdf-fixed-split-input"
                    type="number"
                    min={1}
                    max={totalPages}
                    value={fixedPageCount}
                    onChange={(e) => {
                      applyFixedIntervals(parseInt(e.target.value, 10));
                    }}
                  />
                  <span>{translate("workspace.split.pagesUnit")}</span>
                </div>
              </div>
            )}
          </div>
        )}

        {splitMode === "pages" && (
          <div className="ilovepdf-split-pages-controls">
            <span className="ilovepdf-control-label">
              {translate("workspace.split.extractPagesLabel")}
            </span>
            <p className="ilovepdf-control-hint">{translate("workspace.split.extractPagesHint")}</p>
            <input
              type="text"
              className="ilovepdf-pages-input-field"
              placeholder={translate("workspace.pageGrid.rangePlaceholder")}
              onChange={(e) => {
                const text = e.target.value;
                const set = new Set<number>();
                for (const part of text.split(/[,;]/)) {
                  const tr = part.trim();
                  if (!tr) continue;
                  if (tr.includes("-")) {
                    const [s, end] = tr.split("-").map((v) => parseInt(v, 10));
                    if (!Number.isNaN(s) && !Number.isNaN(end)) {
                      for (let i = s; i <= end; i++) {
                        if (i >= 1 && i <= totalPages) set.add(i);
                      }
                    }
                  } else {
                    const num = parseInt(tr, 10);
                    if (!Number.isNaN(num) && num >= 1 && num <= totalPages) set.add(num);
                  }
                }
                onSelectedPageNumbersChange(Array.from(set).sort((a, b) => a - b));
              }}
            />
          </div>
        )}
      </aside>
    </div>
  );
}
