import { ArrowLeftRight, Check, RotateCw, Trash2, Undo2 } from "lucide-react";
import { type ChangeEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { translate } from "@/i18n";
import { LazyPageThumbnail } from "./LazyPageThumbnail";
import { usePointerReorder } from "./usePointerReorder";

export type PdfPageItem = {
  id: string;
  originalIndex: number;
  rotation: number;
  deleted?: boolean;
};

type PdfPageGridPanelProps = {
  mode: "organize" | "extract";
  totalPages: number;
  pages: PdfPageItem[];
  selectedIndices: number[];
  realThumbnails?: string[];
  onPreviewPageChange?: (page: number) => void;
  onPagesChange?: (pages: PdfPageItem[]) => void;
  onSelectedIndicesChange?: (indices: number[]) => void;
  onRotateAll?: () => void;
  allowRotation?: boolean;
  onResetOrder?: () => void;
  onRotatePage?: (pageIndex: number) => void;
  onDeletePage?: (pageIndex: number) => void;
};

export function PdfPageGridPanel({
  mode,
  totalPages,
  pages,
  selectedIndices,
  realThumbnails,
  onPreviewPageChange,
  onPagesChange,
  onSelectedIndicesChange,
  onRotateAll,
  allowRotation = true,
  onResetOrder,
  onRotatePage,
  onDeletePage,
}: PdfPageGridPanelProps) {
  const [rangeInput, setRangeInput] = useState<string>("");

  const { draggedIndex, dragOverIndex, getItemProps } = usePointerReorder({
    enabled: mode === "organize",
    onReorder: (fromIndex, toIndex) => {
      const newPages = [...pages];
      const [moved] = newPages.splice(fromIndex, 1);
      newPages.splice(toIndex, 0, moved);
      onPagesChange?.(newPages);
    },
  });

  function handleRotate(index: number) {
    if (onRotatePage) {
      onRotatePage(index);
      return;
    }
    const newPages = pages.map((page, i) => {
      if (i === index) {
        const nextRotation = (page.rotation + 90) % 360;
        return { ...page, rotation: nextRotation };
      }
      return page;
    });
    onPagesChange?.(newPages);
  }

  function handleToggleDelete(index: number) {
    if (onDeletePage) {
      onDeletePage(index);
      return;
    }
    const newPages = pages.map((page, i) => {
      if (i === index) {
        return { ...page, deleted: !page.deleted };
      }
      return page;
    });
    onPagesChange?.(newPages);
  }

  function handleToggleSelect(pageNumber: number) {
    let newSelection: number[];
    if (selectedIndices.includes(pageNumber)) {
      newSelection = selectedIndices.filter((idx) => idx !== pageNumber);
    } else {
      newSelection = [...selectedIndices, pageNumber].sort((a, b) => a - b);
    }
    onSelectedIndicesChange?.(newSelection);
  }

  function handleSelectAll() {
    const all = pages.map((p) => p.originalIndex);
    onSelectedIndicesChange?.(all);
  }

  function handleClearSelection() {
    onSelectedIndicesChange?.([]);
  }

  function handleInvertSelection() {
    const all = pages.map((p) => p.originalIndex);
    const inverted = all.filter((p) => !selectedIndices.includes(p));
    onSelectedIndicesChange?.(inverted);
  }

  function handleRangeChange(e: ChangeEvent<HTMLInputElement>) {
    const val = e.target.value;
    setRangeInput(val);

    const parsedIndices = new Set<number>();
    const parts = val.split(/[,;]/);
    for (const part of parts) {
      const trimmed = part.trim();
      if (!trimmed) continue;
      if (trimmed.includes("-")) {
        const [startStr, endStr] = trimmed.split("-");
        const start = parseInt(startStr, 10);
        const end = parseInt(endStr, 10);
        if (!Number.isNaN(start) && !Number.isNaN(end) && start <= end) {
          for (let i = start; i <= end; i++) {
            if (i >= 1 && i <= totalPages) parsedIndices.add(i);
          }
        }
      } else {
        const num = parseInt(trimmed, 10);
        if (!Number.isNaN(num) && num >= 1 && num <= totalPages) {
          parsedIndices.add(num);
        }
      }
    }
    onSelectedIndicesChange?.(Array.from(parsedIndices).sort((a, b) => a - b));
  }

  const activePagesCount = pages.filter((p) => !p.deleted).length;
  const deletedPagesCount = pages.filter((p) => p.deleted).length;

  return (
    <div className="pdf-page-grid-panel">
      {/* Barra de Ações Rápidas no Topo */}
      <div className="pdf-page-grid-toolbar">
        <div className="pdf-page-grid-stats">
          <span className="pdf-page-grid-title">{translate("workspace.pageGrid.title")}</span>
          <span className="pdf-page-grid-counter">
            {translate("workspace.pageGrid.activeCount")
              .replace("{active}", String(activePagesCount))
              .replace("{total}", String(totalPages))}
            {deletedPagesCount > 0 &&
              ` ${translate("workspace.pageGrid.deletedCount").replace("{count}", String(deletedPagesCount))}`}
          </span>
        </div>

        <div className="pdf-page-grid-actions">
          {mode === "organize" ? (
            <>
              {allowRotation && (
                <Button variant="ghost" size="compact" onClick={onRotateAll}>
                  <RotateCw size={14} />
                  <span>{translate("workspace.pageGrid.rotateAll")}</span>
                </Button>
              )}
              <Button variant="ghost" size="compact" onClick={onResetOrder}>
                <ArrowLeftRight size={14} />
                <span>{translate("workspace.pageGrid.resetOrder")}</span>
              </Button>
            </>
          ) : (
            <>
              <Button variant="ghost" size="compact" onClick={handleSelectAll}>
                <Check size={14} />
                <span>{translate("workspace.pageGrid.selectAll")}</span>
              </Button>
              <Button variant="ghost" size="compact" onClick={handleClearSelection}>
                <span>{translate("workspace.pageGrid.clearSelection")}</span>
              </Button>
              <Button variant="ghost" size="compact" onClick={handleInvertSelection}>
                <ArrowLeftRight size={14} />
                <span>{translate("workspace.pageGrid.invert")}</span>
              </Button>
            </>
          )}
        </div>
      </div>

      {mode === "extract" && (
        <div className="pdf-page-extract-bar">
          <div className="pdf-page-extract-input-group">
            <label htmlFor="extract-range-input">
              {translate("workspace.pageGrid.rangeLabel")}
            </label>
            <input
              id="extract-range-input"
              type="text"
              placeholder={translate("workspace.pageGrid.rangePlaceholder")}
              value={rangeInput}
              onChange={handleRangeChange}
              className="pdf-page-range-input"
            />
          </div>
          <div className="pdf-page-extract-badge">
            <strong>{selectedIndices.length}</strong> {translate("common.ofConnector")}{" "}
            <strong>{pages.length}</strong> {translate("workspace.pageGrid.selectedCount")}
          </div>
        </div>
      )}

      {/* Grade Visual de Miniaturas com Drag & Drop */}
      <div className="pdf-page-cards-grid">
        {pages.map((page, index) => {
          const isSelected = mode === "extract" && selectedIndices.includes(page.originalIndex);
          const realThumb = realThumbnails?.[page.originalIndex - 1];
          const isDeleted = Boolean(page.deleted);

          if (mode === "extract") {
            return (
              <button
                type="button"
                key={page.id}
                className={`pdf-page-card ${isSelected ? "pdf-page-card--selected" : ""}`}
                onClick={() => handleToggleSelect(page.originalIndex)}
              >
                <div className="pdf-page-card-header">
                  <span className="pdf-page-badge">
                    {translate("common.pageShort").replace("{page}", String(page.originalIndex))}
                  </span>
                  <div
                    className={`pdf-page-checkbox ${isSelected ? "pdf-page-checkbox--checked" : ""}`}
                  >
                    {isSelected && <Check size={12} strokeWidth={3} />}
                  </div>
                </div>

                <div className="pdf-page-card-preview">
                  <LazyPageThumbnail
                    src={realThumb}
                    pageNumber={page.originalIndex}
                    onRequest={onPreviewPageChange}
                    alt={translate("common.pageGridThumbnailAlt").replace(
                      "{page}",
                      String(page.originalIndex),
                    )}
                    className="pdf-page-thumbnail-img"
                    style={{
                      transform: `rotate(${page.rotation}deg)`,
                      transition: "transform 0.2s ease-in-out",
                    }}
                  />
                </div>
              </button>
            );
          }

          const dragProps = getItemProps(index, !isDeleted);
          const isDragging = draggedIndex === index;
          const isDragOver = dragOverIndex === index && draggedIndex !== index;

          return (
            <div
              key={page.id}
              className={`pdf-page-card ${isDeleted ? "pdf-page-card--deleted" : ""} ${isDragging ? "pdf-page-card--dragging" : ""} ${isDragOver ? "pdf-page-card--drag-over" : ""}`}
              {...dragProps}
            >
              <div className="pdf-page-card-header">
                <span className="pdf-page-badge">
                  {isDeleted
                    ? translate("workspace.pageGrid.pageDeletedShort").replace(
                        "{page}",
                        String(page.originalIndex),
                      )
                    : translate("common.pageShort").replace("{page}", String(page.originalIndex))}
                </span>
              </div>

              <div className="pdf-page-card-preview">
                <LazyPageThumbnail
                  src={realThumb}
                  pageNumber={page.originalIndex}
                  onRequest={onPreviewPageChange}
                  alt={translate("common.pageGridThumbnailAlt").replace(
                    "{page}",
                    String(page.originalIndex),
                  )}
                  className="pdf-page-thumbnail-img"
                  style={{
                    transform: `rotate(${page.rotation}deg)`,
                    transition: "transform 0.2s ease-in-out",
                    opacity: isDeleted ? 0.35 : 1,
                  }}
                />

                {!isDeleted && (
                  <div className="pdf-page-preview-quick-actions">
                    {allowRotation && (
                      <button
                        type="button"
                        className="pdf-page-quick-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleRotate(index);
                        }}
                        title={translate("workspace.pageGrid.rotate")}
                        aria-label={translate("workspace.pageGrid.rotatePageAria").replace(
                          "{page}",
                          String(page.originalIndex),
                        )}
                      >
                        <RotateCw size={13} />
                      </button>
                    )}
                    <button
                      type="button"
                      className="pdf-page-quick-btn pdf-page-quick-btn--danger"
                      onClick={(e) => {
                        e.stopPropagation();
                        handleToggleDelete(index);
                      }}
                      title={translate("workspace.pageGrid.deleteTitle")}
                      aria-label={translate("workspace.pageGrid.deletePageAria").replace(
                        "{page}",
                        String(page.originalIndex),
                      )}
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                )}

                {isDeleted && (
                  <div className="pdf-page-deleted-overlay">
                    <span className="pdf-page-deleted-text">
                      {translate("workspace.pageGrid.deletedOverlay")}
                    </span>
                    <button
                      type="button"
                      className="pdf-page-undo-btn"
                      onClick={(e) => {
                        e.stopPropagation();
                        handleToggleDelete(index);
                      }}
                    >
                      <Undo2 size={13} />
                      <span>{translate("workspace.pageGrid.undo")}</span>
                    </button>
                  </div>
                )}
              </div>

              <div className="pdf-page-card-toolbar">
                {!isDeleted ? (
                  <>
                    {allowRotation && (
                      <button
                        type="button"
                        className="pdf-page-tool-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleRotate(index);
                        }}
                        title={translate("workspace.pageGrid.rotate")}
                      >
                        <RotateCw size={14} />
                      </button>
                    )}
                    <button
                      type="button"
                      className="pdf-page-tool-btn pdf-page-tool-btn--danger"
                      onClick={(e) => {
                        e.stopPropagation();
                        handleToggleDelete(index);
                      }}
                      title={translate("workspace.pageGrid.deleteThisTitle")}
                    >
                      <Trash2 size={14} />
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    className="pdf-page-tool-btn pdf-page-tool-btn--undo-full"
                    onClick={(e) => {
                      e.stopPropagation();
                      handleToggleDelete(index);
                    }}
                  >
                    <Undo2 size={13} />
                    <span>{translate("workspace.pageGrid.recoverPage")}</span>
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
