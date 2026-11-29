import { FileArchive, Sparkles, Zap } from "lucide-react";
import { translate } from "@/i18n";
import type { ImageCompressionLevel } from "@/platform/image-engine";

interface ImageCompressPanelProps {
  readonly fileName: string;
  readonly fileSizeBytes: number;
  readonly dimensions?: { width: number; height: number };
  readonly thumbnailUrl?: string;
  readonly losslessOnly?: boolean;
  readonly level: ImageCompressionLevel;
  readonly onLevelChange: (level: ImageCompressionLevel) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function estimateCompressedSize(
  fileSizeBytes: number,
  level: ImageCompressionLevel,
  losslessOnly: boolean,
): {
  readonly estimatedBytes: number;
  readonly percentReduction: number;
} {
  if (losslessOnly) {
    const ratio = level === "extreme" ? 0.78 : level === "less" ? 0.88 : 0.84;
    const estimated = Math.round(fileSizeBytes * ratio);
    return { estimatedBytes: estimated, percentReduction: Math.round((1 - ratio) * 100) };
  }
  const ratio = level === "extreme" ? 0.35 : level === "less" ? 0.8 : 0.55;
  const estimated = Math.round(fileSizeBytes * ratio);
  return { estimatedBytes: estimated, percentReduction: Math.round((1 - ratio) * 100) };
}

export function ImageCompressPanel({
  fileName,
  fileSizeBytes,
  dimensions,
  thumbnailUrl,
  level,
  losslessOnly = false,
  onLevelChange,
}: ImageCompressPanelProps) {
  const options: Array<{
    readonly id: ImageCompressionLevel;
    readonly titleKey:
      | "imageCompress.levelRecommended"
      | "imageCompress.levelExtreme"
      | "imageCompress.levelLess";
    readonly descKey:
      | "imageCompress.levelRecommendedDesc"
      | "imageCompress.levelExtremeDesc"
      | "imageCompress.levelLessDesc";
    readonly icon: typeof Sparkles;
  }> = [
    {
      id: "recommended",
      titleKey: "imageCompress.levelRecommended",
      descKey: "imageCompress.levelRecommendedDesc",
      icon: Sparkles,
    },
    {
      id: "extreme",
      titleKey: "imageCompress.levelExtreme",
      descKey: "imageCompress.levelExtremeDesc",
      icon: Zap,
    },
    {
      id: "less",
      titleKey: "imageCompress.levelLess",
      descKey: "imageCompress.levelLessDesc",
      icon: FileArchive,
    },
  ];

  const { estimatedBytes, percentReduction } = estimateCompressedSize(
    fileSizeBytes,
    level,
    losslessOnly,
  );

  return (
    <div className="image-tool-panel" data-workspace-panel>
      {/* Pré-visualização da Imagem */}
      <div data-workspace-part="document">
        <div className="bg-surface-raised rounded-2xl border border-border p-5 flex flex-col sm:flex-row items-center gap-5 shadow-xs">
          {thumbnailUrl ? (
            <div className="image-tool-preview rounded-xl overflow-hidden bg-surface-muted border border-border shrink-0 flex items-center justify-center">
              <img src={thumbnailUrl} alt={fileName} className="w-full h-full object-contain" />
            </div>
          ) : (
            <div className="image-tool-preview rounded-xl bg-blue-500/10 border border-blue-500/20 shrink-0 flex items-center justify-center text-blue-600">
              <FileArchive className="w-10 h-10" />
            </div>
          )}

          <div className="flex flex-col gap-1 min-w-0 flex-1 text-center sm:text-left">
            <span className="font-bold text-text-primary text-base truncate" title={fileName}>
              {fileName}
            </span>
            <div className="flex flex-wrap items-center justify-center sm:justify-start gap-2 text-xs text-text-secondary mt-1">
              <span className="px-2 py-0.5 rounded-md bg-surface-muted border border-border font-medium">
                {formatBytes(fileSizeBytes)}
              </span>
              {dimensions && (
                <span className="px-2 py-0.5 rounded-md bg-surface-muted border border-border font-medium">
                  {dimensions.width} × {dimensions.height} px
                </span>
              )}
            </div>
          </div>
        </div>
      </div>
      <div data-workspace-part="options">
        {/* Seleção do Nível de Compressão */}
        <div className="flex flex-col gap-3">
          <span className="text-sm font-bold text-text-primary">
            {translate(losslessOnly ? "imageCompress.pngTitle" : "imageCompress.levelLabel")}
          </span>
          {(!losslessOnly ||
            (typeof Worker !== "undefined" && typeof OffscreenCanvas !== "undefined")) && (
            <div className="image-format-options">
              {options.map((opt) => {
                const isSelected = level === opt.id;
                const Icon = opt.icon;

                return (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => onLevelChange(opt.id)}
                    aria-pressed={isSelected}
                    className={`flex flex-col p-4 rounded-xl border text-left transition-all duration-200 cursor-pointer ${
                      isSelected
                        ? "bg-blue-600/10 border-blue-600 ring-2 ring-blue-600/30 text-text-primary"
                        : "bg-surface-raised border-border hover:border-blue-500/50 hover:bg-surface-muted/60 text-text-secondary"
                    }`}
                  >
                    <div className="flex items-center gap-2 mb-2">
                      <Icon
                        className={`w-4 h-4 shrink-0 ${isSelected ? "text-blue-600" : "text-text-muted"}`}
                      />
                      <span className="text-sm font-bold text-text-primary">
                        {losslessOnly
                          ? translate(
                              opt.id === "less"
                                ? "imageCompress.pngFast"
                                : opt.id === "extreme"
                                  ? "imageCompress.pngIntensive"
                                  : "imageCompress.pngBalanced",
                            )
                          : translate(opt.titleKey)}
                      </span>
                    </div>
                    <p className="text-xs text-text-secondary leading-relaxed">
                      {losslessOnly ? translate("imageCompress.pngEffort") : translate(opt.descKey)}
                    </p>
                  </button>
                );
              })}
            </div>
          )}
          <div className="bg-surface-raised border border-border rounded-xl p-3 flex items-center justify-between text-xs text-text-secondary mt-1">
            <span className="flex items-center gap-1.5 font-medium">
              <Sparkles className="w-3.5 h-3.5 text-blue-600 shrink-0" />
              {translate("imageCompress.estimatedReduction").replace(
                "{percent}",
                String(percentReduction),
              )}
            </span>
            <span className="font-bold text-text-primary">~{formatBytes(estimatedBytes)}</span>
          </div>
        </div>
        <p className="image-processing-limits">{translate("imageCompress.pngHint")}</p>
      </div>
    </div>
  );
}
