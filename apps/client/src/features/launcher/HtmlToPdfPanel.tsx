import { Code, FileCode, Globe, Layout, UploadCloud } from "lucide-react";
import { type ChangeEvent, useEffect, useMemo, useState } from "react";
import { translate } from "@/i18n";
import { localHtmlPreview } from "@/platform/html-local-document";

const HTML_PREVIEW_FAST_LIMIT = 200_000;
const HTML_PREVIEW_DEBOUNCE_MS = 220;
const MAX_HTML_FILE_BYTES = 16 * 1024 * 1024;

export interface HtmlToPdfPanelProps {
  readonly fileName?: string;
  readonly htmlContent: string;
  readonly onHtmlContentChange: (content: string) => void;
  readonly onFileUpload: (file: File) => void;
  readonly pageSize: "A4" | "Letter" | "A3";
  readonly onPageSizeChange: (size: "A4" | "Letter" | "A3") => void;
  readonly orientation: "portrait" | "landscape";
  readonly onOrientationChange: (orientation: "portrait" | "landscape") => void;
  readonly margin: "none" | "small" | "normal" | "wide";
  readonly onMarginChange: (margin: "none" | "small" | "normal" | "wide") => void;
}

const DEFAULT_SAMPLE_HTML = `<!DOCTYPE html>
<html>
<head>
  <title>${translate("htmlToPdf.sampleTitle")}</title>
  <style>
    body { font-family: sans-serif; color: #1e293b; padding: 20px; }
    h1 { color: #0284c7; border-bottom: 2px solid #e2e8f0; padding-bottom: 8px; }
    p { line-height: 1.6; }
    table { width: 100%; border-collapse: collapse; margin-top: 16px; }
    th, td { border: 1px solid #cbd5e1; padding: 8px 12px; text-align: left; }
    th { background-color: #f1f5f9; color: #0f172a; }
  </style>
</head>
<body>
  <h1>${translate("htmlToPdf.sampleHeading")}</h1>
  <p>${translate("htmlToPdf.sampleDescription")}</p>
  <table>
    <thead>
      <tr>
        <th>${translate("htmlToPdf.sampleColModule")}</th>
        <th>${translate("htmlToPdf.sampleColStatus")}</th>
        <th>${translate("htmlToPdf.sampleColEfficiency")}</th>
      </tr>
    </thead>
    <tbody>
      <tr>
        <td>${translate("htmlToPdf.sampleRow1Module")}</td>
        <td>${translate("htmlToPdf.sampleRow1Status")}</td>
        <td>${translate("htmlToPdf.sampleRow1Efficiency")}</td>
      </tr>
      <tr>
        <td>${translate("htmlToPdf.sampleRow2Module")}</td>
        <td>${translate("htmlToPdf.sampleRow2Status")}</td>
        <td>${translate("htmlToPdf.sampleRow2Efficiency")}</td>
      </tr>
    </tbody>
  </table>
</body>
</html>`;

export function HtmlToPdfPanel({
  fileName,
  htmlContent,
  onHtmlContentChange,
  onFileUpload,
  pageSize,
  onPageSizeChange,
  orientation,
  onOrientationChange,
  margin,
  onMarginChange,
}: HtmlToPdfPanelProps) {
  const [debouncedHtml, setDebouncedHtml] = useState(htmlContent);
  const [forceFullPreview, setForceFullPreview] = useState(false);
  const [fileError, setFileError] = useState<string | null>(null);

  useEffect(() => {
    setForceFullPreview(false);
    if (htmlContent.length <= 20_000) {
      setDebouncedHtml(htmlContent);
      return;
    }
    const timer = window.setTimeout(() => {
      setDebouncedHtml(htmlContent);
    }, HTML_PREVIEW_DEBOUNCE_MS);
    return () => window.clearTimeout(timer);
  }, [htmlContent]);

  const isTruncatedPreview = !forceFullPreview && debouncedHtml.length > HTML_PREVIEW_FAST_LIMIT;

  const previewSrcDoc = useMemo(() => {
    const source = isTruncatedPreview
      ? `${debouncedHtml.slice(0, HTML_PREVIEW_FAST_LIMIT)}\n<!-- ${translate("htmlToPdf.partialPreviewComment")} -->`
      : debouncedHtml;
    const raw =
      source ||
      `<p style='color:#94a3b8;padding:20px;font-family:sans-serif;'>${translate("htmlToPdf.previewEmpty")}</p>`;
    try {
      return localHtmlPreview(raw);
    } catch {
      return localHtmlPreview(
        `<p style='color:#dc2626;padding:20px;font-family:sans-serif;'>${translate("htmlToPdf.previewError")}</p>`,
      );
    }
  }, [debouncedHtml, isTruncatedPreview]);
  const [activeTab, setActiveTab] = useState<"code" | "upload">(htmlContent ? "code" : "upload");

  function handleFileChange(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (file) {
      if (file.size === 0) {
        setFileError(translate("htmlToPdf.emptyFile"));
        e.target.value = "";
        return;
      }
      if (file.size > MAX_HTML_FILE_BYTES) {
        setFileError(translate("htmlToPdf.fileTooLarge"));
        e.target.value = "";
        return;
      }
      setFileError(null);
      const reader = new FileReader();
      reader.onload = (event) => {
        const text = typeof event.target?.result === "string" ? event.target.result : "";
        if (!text.trim()) {
          setFileError(translate("htmlToPdf.emptyHtml"));
          return;
        }
        onFileUpload(file);
        onHtmlContentChange(text);
        setActiveTab("code");
      };
      reader.onerror = () => {
        setFileError(translate("htmlToPdf.fileReadError"));
      };
      reader.readAsText(file);
      e.target.value = "";
    }
  }

  function handleLoadSample() {
    setFileError(null);
    onHtmlContentChange(DEFAULT_SAMPLE_HTML);
    setActiveTab("code");
  }

  return (
    <div
      data-workspace-panel
      data-workspace-layout="toolbar"
      className="flex flex-col gap-3 w-full max-w-7xl mx-auto min-h-0 h-full"
      data-testid="html-to-pdf-panel"
    >
      {/* Compact Toolbar Strip */}
      <div
        data-workspace-part="toolbar"
        className="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 bg-surface border-b border-border"
      >
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="w-8 h-8 rounded-lg bg-amber-500/10 dark:bg-amber-500/20 text-amber-600 dark:text-amber-400 flex items-center justify-center shrink-0">
            <Globe className="w-4 h-4" />
          </div>
          <p className="text-xs text-text-secondary truncate m-0 flex items-center gap-1.5">
            {fileName && (
              <>
                <strong className="font-semibold text-text-primary">{fileName}</strong>
                <span aria-hidden="true">•</span>
              </>
            )}
            <span>
              {htmlContent.length > 0
                ? translate("htmlToPdf.charsSummary")
                    .replace("{count}", String(htmlContent.length))
                    .replace(
                      "{orientation}",
                      orientation === "portrait"
                        ? translate("htmlToPdf.orientationPortrait")
                        : translate("htmlToPdf.orientationLandscape"),
                    )
                : translate("htmlToPdf.toolbarHint")}
            </span>
          </p>
        </div>

        {/* Tab buttons */}
        <div className="flex items-center p-1 rounded-xl bg-surface-secondary border border-border">
          <button
            type="button"
            onClick={() => setActiveTab("code")}
            className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-all ${
              activeTab === "code"
                ? "bg-surface text-text-primary shadow-xs"
                : "text-text-tertiary hover:text-text-primary"
            }`}
          >
            <Code className="w-3.5 h-3.5 inline-block mr-1.5" />
            {translate("htmlToPdf.tabCode")}
          </button>
          <button
            type="button"
            onClick={() => setActiveTab("upload")}
            className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-all ${
              activeTab === "upload"
                ? "bg-surface text-text-primary shadow-xs"
                : "text-text-tertiary hover:text-text-primary"
            }`}
          >
            <UploadCloud className="w-3.5 h-3.5 inline-block mr-1.5" />
            {translate("htmlToPdf.tabUpload")}
          </button>
        </div>
      </div>

      <div data-workspace-part="options">
        {/* Settings Grid */}
        <div className="grid grid-cols-1 gap-3 p-3.5 rounded-xl bg-surface-secondary/40 border border-border">
          {/* Page Size */}
          <div className="flex flex-col gap-1.5">
            <label htmlFor="html-page-size" className="text-xs font-medium text-text-secondary">
              {translate("htmlToPdf.pageSize")}
            </label>
            <select
              id="html-page-size"
              value={pageSize}
              onChange={(e) => onPageSizeChange(e.target.value as "A4" | "Letter" | "A3")}
              className="w-full px-3 py-2 text-xs rounded-xl border border-border bg-surface text-text-primary focus:outline-hidden focus:ring-2 focus:ring-amber-500/40"
            >
              <option value="A4">{translate("htmlToPdf.sizeA4")}</option>
              <option value="Letter">{translate("htmlToPdf.sizeLetter")}</option>
              <option value="A3">{translate("htmlToPdf.sizeA3")}</option>
            </select>
          </div>

          {/* Orientation */}
          <div className="flex flex-col gap-1.5">
            <label htmlFor="html-orientation" className="text-xs font-medium text-text-secondary">
              {translate("htmlToPdf.orientation")}
            </label>
            <select
              id="html-orientation"
              value={orientation}
              onChange={(e) => onOrientationChange(e.target.value as "portrait" | "landscape")}
              className="w-full px-3 py-2 text-xs rounded-xl border border-border bg-surface text-text-primary focus:outline-hidden focus:ring-2 focus:ring-amber-500/40"
            >
              <option value="portrait">{translate("htmlToPdf.orientationPortrait")}</option>
              <option value="landscape">{translate("htmlToPdf.orientationLandscape")}</option>
            </select>
          </div>

          {/* Margins */}
          <div className="flex flex-col gap-1.5">
            <label htmlFor="html-margins" className="text-xs font-medium text-text-secondary">
              {translate("htmlToPdf.margins")}
            </label>
            <select
              id="html-margins"
              value={margin}
              onChange={(e) =>
                onMarginChange(e.target.value as "none" | "small" | "normal" | "wide")
              }
              className="w-full px-3 py-2 text-xs rounded-xl border border-border bg-surface text-text-primary focus:outline-hidden focus:ring-2 focus:ring-amber-500/40"
            >
              <option value="none">{translate("htmlToPdf.marginsNone")}</option>
              <option value="small">{translate("htmlToPdf.marginsSmall")}</option>
              <option value="normal">{translate("htmlToPdf.marginsNormal")}</option>
              <option value="wide">{translate("htmlToPdf.marginsWide")}</option>
            </select>
          </div>
        </div>
      </div>
      <div data-workspace-part="document" className="p-4 flex flex-col gap-3 min-h-0 flex-1 h-full">
        {/* Editor & Preview Area */}
        <p className="text-xs sm:text-sm text-text-secondary m-0">
          {translate("htmlToPdf.layoutNotice")}
        </p>
        {fileError && (
          <div
            role="alert"
            className="rounded-xl border border-red-300 bg-red-50 px-3 py-2 text-xs text-red-700 dark:border-red-900/60 dark:bg-red-950/40 dark:text-red-300"
          >
            {fileError}
          </div>
        )}
        {activeTab === "upload" && !htmlContent ? (
          <div className="flex flex-col items-center justify-center flex-1 min-h-[260px] p-8 border-2 border-dashed border-border rounded-2xl bg-surface text-center hover:border-amber-500/50 transition-colors">
            <UploadCloud className="w-12 h-12 text-amber-500 mb-4" />
            <h3 className="text-base font-semibold text-text-primary mb-1">
              {translate("htmlToPdf.uploadHeading")}
            </h3>
            <p className="text-xs text-text-tertiary mb-6 max-w-sm">
              {translate("htmlToPdf.uploadFormats")}
            </p>
            <label className="cursor-pointer">
              <span className="px-5 py-2.5 rounded-xl bg-amber-500 text-white font-medium text-xs hover:bg-amber-600 transition-colors shadow-xs">
                {translate("htmlToPdf.chooseFile")}
              </span>
              <input
                type="file"
                accept=".html,.htm,text/html"
                className="hidden"
                onChange={handleFileChange}
              />
            </label>
            <button
              type="button"
              onClick={handleLoadSample}
              className="mt-4 text-xs text-amber-600 hover:underline"
            >
              {translate("htmlToPdf.loadSampleLink")}
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 flex-1 min-h-0">
            {/* Code Editor */}
            <div className="flex flex-col gap-2 min-h-0 h-full">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-text-secondary flex items-center gap-1.5">
                  <FileCode className="w-4 h-4 text-amber-500" />
                  {translate("htmlToPdf.codeTitle")}
                </span>
                <button
                  type="button"
                  onClick={handleLoadSample}
                  className="text-[11px] text-amber-600 dark:text-amber-400 hover:underline"
                >
                  {translate("htmlToPdf.loadSample")}
                </button>
              </div>
              <textarea
                data-testid="html-code-input"
                value={htmlContent}
                onChange={(e) => onHtmlContentChange(e.target.value)}
                placeholder={translate("htmlToPdf.codePlaceholder")}
                className="w-full flex-1 min-h-[240px] p-4 rounded-2xl border border-border bg-surface font-mono text-xs text-text-primary focus:outline-hidden focus:ring-2 focus:ring-amber-500/40 resize-none"
              />
            </div>

            {/* Live Sandbox Preview */}
            <div className="flex flex-col gap-2 min-h-0 h-full">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-semibold text-text-secondary flex items-center gap-1.5">
                  <Layout className="w-4 h-4 text-amber-500" />
                  {translate("htmlToPdf.preview")}
                </span>
                {isTruncatedPreview && (
                  <button
                    type="button"
                    onClick={() => setForceFullPreview(true)}
                    className="text-[11px] text-amber-600 dark:text-amber-400 hover:underline"
                  >
                    {translate("htmlToPdf.fastPreviewLoadAll").replace(
                      "{count}",
                      String(Math.round(HTML_PREVIEW_FAST_LIMIT / 1000)),
                    )}
                  </button>
                )}
              </div>
              <div className="w-full flex-1 min-h-[240px] rounded-2xl border border-border bg-white overflow-hidden shadow-xs">
                <iframe
                  title={translate("htmlToPdf.previewIframeTitle")}
                  srcDoc={previewSrcDoc}
                  sandbox=""
                  className="w-full h-full border-none"
                />
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
