import { AlertTriangle, FileX2, Trash2, Undo2, X } from "lucide-react";
import { type ChangeEvent, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { translate } from "@/i18n";
import { LazyPageThumbnail } from "./LazyPageThumbnail";
import { parsePageRange } from "./page-range-input";

export interface RemovePagesPanelProps {
  readonly onRangeValidityChange?: (valid: boolean) => void;
  readonly fileName: string;
  readonly fileSizeBytes: number;
  readonly totalPages: number;
  readonly pageThumbnails?: readonly string[];
  readonly onPreviewPageChange?: (page: number) => void;
  readonly pagesToRemove: readonly number[];
  readonly onPagesToRemoveChange: (pages: number[]) => void;
}

export function RemovePagesPanel({
  onRangeValidityChange,
  fileName,
  fileSizeBytes,
  totalPages,
  pageThumbnails = [],
  onPreviewPageChange,
  pagesToRemove,
  onPagesToRemoveChange,
}: RemovePagesPanelProps) {
  const [rangeInput, setRangeInput] = useState("");
  const [rangeValid, setRangeValid] = useState(true);
  function selectPages(pages: number[]) {
    setRangeInput("");
    setRangeValid(true);
    onRangeValidityChange?.(true);
    onPagesToRemoveChange(pages);
  }
  const removeSet = useMemo(() => new Set(pagesToRemove), [pagesToRemove]);
  const remainingCount = Math.max(0, totalPages - removeSet.size);
  const isAllSelected = totalPages > 0 && removeSet.size >= totalPages;

  function togglePage(pageNum: number) {
    if (removeSet.has(pageNum)) {
      selectPages(pagesToRemove.filter((p) => p !== pageNum));
    } else {
      selectPages([...pagesToRemove, pageNum].sort((a, b) => a - b));
    }
  }

  function handleRangeChange(e: ChangeEvent<HTMLInputElement>) {
    const val = e.target.value;
    setRangeInput(val);
    const parsed = parsePageRange(val, totalPages);
    setRangeValid(parsed.valid);
    onRangeValidityChange?.(parsed.valid);
    onPagesToRemoveChange(parsed.pages);
  }

  function handleSelectEven() {
    const evens: number[] = [];
    for (let i = 2; i <= totalPages; i += 2) evens.push(i);
    selectPages(evens);
  }

  function handleSelectOdd() {
    const odds: number[] = [];
    for (let i = 1; i <= totalPages; i += 2) odds.push(i);
    selectPages(odds);
  }

  function handleInvert() {
    const inverted: number[] = [];
    for (let i = 1; i <= totalPages; i++) {
      if (!removeSet.has(i)) inverted.push(i);
    }
    selectPages(inverted);
  }

  function handleClear() {
    setRangeInput("");
    selectPages([]);
  }

  return (
    <div className="flex flex-col gap-3 w-full mx-auto p-3 sm:p-4" data-testid="remove-pages-panel">
      {/* Top Header Card */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 px-4 py-2.5 rounded-xl bg-surface border border-border shadow-xs">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-9 h-9 rounded-lg bg-red-500/10 dark:bg-red-500/20 text-red-600 dark:text-red-400 flex items-center justify-center shrink-0">
            <FileX2 className="w-5 h-5" />
          </div>
          <div className="min-w-0">
            <h2 className="text-sm font-semibold text-text-primary truncate">{fileName}</h2>
            {!rangeValid && (
              <p id="page-range-error" role="alert">
                {translate("pages.invalidRange")}
              </p>
            )}
            <p className="text-xs text-text-tertiary">
              {totalPages}{" "}
              {totalPages === 1 ? translate("common.pageSingular") : translate("common.pagePlural")}{" "}
              • {(fileSizeBytes / (1024 * 1024)).toFixed(2)} MB
            </p>
          </div>
        </div>

        {/* Status badges */}
        <div className="flex items-center gap-2 flex-wrap">
          <span
            className={`px-3 py-1 rounded-full text-xs font-medium border ${
              isAllSelected
                ? "bg-red-500/10 text-red-600 border-red-500/30 dark:bg-red-950/40 dark:text-red-300"
                : removeSet.size > 0
                  ? "bg-amber-500/10 text-amber-600 border-amber-500/30 dark:bg-amber-950/40 dark:text-amber-300"
                  : "bg-surface-secondary text-text-secondary border-border"
            }`}
          >
            {translate("removePages.selectedCount").replace("{count}", String(removeSet.size))}
          </span>
          <span className="px-3 py-1 rounded-full text-xs font-medium bg-surface-secondary text-text-tertiary border border-border">
            {translate("removePages.remainingCount").replace("{count}", String(remainingCount))}
          </span>
        </div>
      </div>

      {isAllSelected && (
        <div className="flex items-center gap-3 px-4 py-2.5 rounded-xl bg-red-500/10 border border-red-500/30 text-red-600 dark:text-red-300 text-sm">
          <AlertTriangle className="w-5 h-5 shrink-0" />
          <span>{translate("removePages.cannotRemoveAll")}</span>
        </div>
      )}

      {/* Toolbar Controls */}
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 px-3 py-2.5 rounded-xl bg-surface-secondary/50 border border-border">
        {/* Quick range input */}
        <div className="flex items-center gap-2 flex-1 max-w-md">
          <label
            htmlFor="quick-remove-range"
            className="text-xs font-medium text-text-secondary whitespace-nowrap"
          >
            {translate("removePages.quickRangeLabel")}:
          </label>
          <input
            id="quick-remove-range"
            aria-invalid={!rangeValid}
            aria-describedby={!rangeValid ? "page-range-error" : undefined}
            type="text"
            className="flex-1 px-3 py-1.5 text-xs rounded-lg border border-border bg-surface text-text-primary placeholder:text-text-tertiary focus:outline-hidden focus:ring-2 focus:ring-red-500/40"
            placeholder={translate("removePages.quickRangePlaceholder")}
            value={rangeInput}
            onChange={handleRangeChange}
          />
        </div>

        {/* Quick action buttons */}
        <div className="flex items-center flex-wrap gap-2">
          <Button
            type="button"
            variant="secondary"
            size="compact"
            onClick={handleSelectEven}
            className="text-xs h-8"
          >
            {translate("removePages.evenPages")}
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="compact"
            onClick={handleSelectOdd}
            className="text-xs h-8"
          >
            {translate("removePages.oddPages")}
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="compact"
            onClick={handleInvert}
            className="text-xs h-8"
          >
            <Undo2 className="w-3.5 h-3.5 mr-1" />
            {translate("removePages.invertSelection")}
          </Button>
          {removeSet.size > 0 && (
            <Button
              type="button"
              variant="ghost"
              size="compact"
              onClick={handleClear}
              className="text-xs h-8 text-red-600 hover:text-red-700 hover:bg-red-500/10"
            >
              <X className="w-3.5 h-3.5 mr-1" />
              {translate("removePages.clearSelection")}
            </Button>
          )}
        </div>
      </div>

      <p className="text-xs text-text-tertiary">{translate("removePages.instruction")}</p>

      {/* Pages Grid */}
      <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4 content-start items-start">
        {Array.from({ length: totalPages }, (_, i) => {
          const pageNum = i + 1;
          const isMarked = removeSet.has(pageNum);

          return (
            <button
              type="button"
              key={`page-card-${pageNum}`}
              aria-pressed={isMarked}
              data-testid={`page-card-${pageNum}`}
              onClick={() => togglePage(pageNum)}
              className={`group relative flex flex-col items-center justify-between p-3 rounded-2xl border transition-all cursor-pointer select-none text-left w-full ${
                isMarked
                  ? "bg-red-500/10 border-red-500/50 dark:bg-red-950/30 dark:border-red-500/60 shadow-xs"
                  : "bg-surface border-border hover:border-red-500/40 hover:shadow-xs"
              }`}
            >
              {/* Header Badge */}
              <div className="w-full flex items-center justify-between mb-2">
                <span
                  className={`text-xs font-semibold px-2 py-0.5 rounded-full ${
                    isMarked ? "bg-red-500 text-white" : "bg-surface-secondary text-text-secondary"
                  }`}
                >
                  {translate("common.pageShort").replace("{page}", String(pageNum))}
                </span>

                <div
                  className={`w-6 h-6 rounded-md flex items-center justify-center transition-colors ${
                    isMarked
                      ? "bg-red-500 text-white"
                      : "text-text-tertiary hover:text-red-600 hover:bg-red-500/10"
                  }`}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </div>
              </div>

              {/* Thumbnail Container */}
              <div className="relative w-full aspect-[1/1.414] rounded-lg overflow-hidden border border-border/60 bg-white flex items-center justify-center">
                <LazyPageThumbnail
                  src={pageThumbnails[i]}
                  pageNumber={pageNum}
                  onRequest={onPreviewPageChange}
                  alt={translate("common.pageThumbnailAlt").replace("{page}", String(pageNum))}
                  className={`w-full h-full object-contain transition-opacity duration-200 ${
                    isMarked ? "opacity-30 grayscale" : "opacity-100"
                  }`}
                  loading="lazy"
                />

                {isMarked && (
                  <div className="absolute inset-0 flex flex-col items-center justify-center bg-red-600/20 backdrop-blur-[1px]">
                    <div className="w-8 h-8 rounded-full bg-red-600 text-white flex items-center justify-center shadow-md">
                      <Trash2 className="w-4 h-4" />
                    </div>
                    <span className="text-[10px] font-bold text-red-600 dark:text-red-300 mt-1 uppercase tracking-wider bg-white/90 dark:bg-black/90 px-2 py-0.5 rounded">
                      {translate("removePages.badge")}
                    </span>
                  </div>
                )}
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
