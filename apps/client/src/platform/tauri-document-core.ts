import type { CommandRequest, CommandResponse, DocumentCoreCommand } from "@nexohub/contracts";
import { ToolRunError } from "@nexohub/tool-sdk";
import { translate } from "@/i18n";
import type { DocumentCorePort } from "./document-core";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: {
      invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
    };
  }
}

import { tauriSupportedToolIds } from "./tool-availability";

export type LauncherOutputMimeType =
  | "text/plain"
  | "application/zip"
  | "image/jpeg"
  | "application/pdf";

export function normalizeLauncherOutputMimeType(
  toolId: string,
  rawMimeType: string,
): LauncherOutputMimeType {
  if (toolId === "text-compare" || toolId === "text-translate" || toolId === "text-review") {
    return "text/plain";
  }
  const normalized = rawMimeType.split(";")[0]?.trim().toLowerCase() ?? "";
  if (normalized === "application/zip") return "application/zip";
  if (normalized === "image/jpeg") return "image/jpeg";
  if (normalized === "text/plain") return "text/plain";
  return "application/pdf";
}

export class TauriDocumentCorePort implements DocumentCorePort {
  readonly supportedToolIds: ReadonlySet<string> = tauriSupportedToolIds;
  readonly ocrEngine = "core" as const;
  readonly translationEngine = "core" as const;

  private projectPath: string | null = null;

  async saveOutputFile(request: { blob: Blob; fileName: string }): Promise<boolean> {
    if (request.blob.size > 256 * 1024 * 1024) {
      throw new ToolRunError("INVALID_INPUT", translate("platform.tauri.exportTooLarge"));
    }
    const path = await this.invoke("save_launcher_output", {
      fileName: request.fileName,
      bytes: new Uint8Array(await request.blob.arrayBuffer()),
    });
    return path !== null;
  }

  private async ensureProjectPath(): Promise<string> {
    if (!this.projectPath) {
      const folder = await this.invoke("pick_project_folder", {});
      if (!folder) {
        throw new ToolRunError("CANCELLED", translate("platform.tauri.folderPickCancelled"));
      }
      const normalized = folder.path.replace(/[\\/]$/, "");
      const projectPath = normalized.toLowerCase().endsWith(".nexohub")
        ? normalized
        : `${normalized}/NexoHub.nexohub`;
      try {
        await this.invoke("open_project", { projectPath });
      } catch (error) {
        if (
          typeof error !== "object" ||
          error === null ||
          !("code" in error) ||
          error.code !== "PROJECT_NOT_FOUND"
        )
          throw error;
        await this.invoke("create_project", { projectPath, name: "NexoHub" });
      }
      this.projectPath = projectPath;
    }
    return this.projectPath;
  }

  async persistLauncherResult(request: {
    toolId:
      | "pdf-merge"
      | "pdf-split"
      | "pdf-rotate"
      | "text-compare"
      | "images-to-pdf"
      | "pdf-to-jpg"
      | "pdf-watermark"
      | "pdf-page-numbers"
      | "pdf-ocr"
      | "text-translate"
      | "text-review";
    files: readonly File[];
    output: Blob;
    parameters: Readonly<Record<string, unknown>>;
  }): Promise<Blob> {
    const limit = 256 * 1024 * 1024;
    if (
      request.files.length === 0 ||
      request.files.length > 64 ||
      request.files.some((file) => file.size > limit) ||
      request.output.size > limit
    ) {
      throw new ToolRunError("INVALID_INPUT", translate("platform.tauri.operationLimit"));
    }
    const projectPath = await this.ensureProjectPath();
    const imported = [];
    for (const file of request.files) {
      const normalizedFileType = file.type.split(";")[0]?.trim().toLowerCase() ?? "";
      const mimeType =
        normalizedFileType ||
        (request.toolId === "text-compare" ||
        request.toolId === "text-translate" ||
        request.toolId === "text-review"
          ? "text/plain"
          : request.toolId === "images-to-pdf"
            ? "image/jpeg"
            : "application/pdf");
      imported.push(
        await this.invoke("import_document_bytes", {
          projectPath,
          title: file.name,
          mimeType,
          bytes: new Uint8Array(await file.arrayBuffer()),
        }),
      );
    }
    const mimeType = normalizeLauncherOutputMimeType(request.toolId, request.output.type);
    const result = await this.invoke("record_launcher_result", {
      projectPath,
      documentId: imported[0].document.id,
      inputArtifactIds: imported.map((item) => item.artifact.id),
      toolId: request.toolId,
      mimeType,
      bytes: new Uint8Array(await request.output.arrayBuffer()),
      parameters: request.parameters,
    });
    const bytes = await this.invoke("read_artifact_bytes", {
      projectPath,
      artifactId: result.artifact.id,
    });
    return new Blob([new Uint8Array(bytes)], { type: mimeType });
  }

  async executePdfTool(request: {
    toolId: "pdf-compress" | "pdf-organize";
    file: File;
    pageOrder?: readonly number[];
    pageRotations?: readonly number[];
    compressionLevel?: "less" | "recommended" | "extreme";
  }): Promise<Blob> {
    if (request.file.size > 256 * 1024 * 1024) {
      throw new ToolRunError("INVALID_INPUT", translate("platform.tauri.fileLimit"));
    }
    const projectPath = await this.ensureProjectPath();
    const buffer = await request.file.arrayBuffer();
    const imported = await this.invoke("import_document_bytes", {
      projectPath,
      title: request.file.name,
      mimeType: "application/pdf",
      bytes: new Uint8Array(buffer),
    });
    const result =
      request.toolId === "pdf-compress"
        ? await this.invoke("compress_pdf", {
            projectPath,
            documentId: imported.document.id,
            artifactId: imported.artifact.id,
            compressionLevel:
              request.compressionLevel === "extreme"
                ? 9
                : request.compressionLevel === "less"
                  ? 3
                  : 6,
          })
        : await this.invoke("organize_pdf", {
            projectPath,
            documentId: imported.document.id,
            artifactId: imported.artifact.id,
            pageOrder: request.pageOrder ?? [],
            pageRotations: request.pageRotations,
          });
    const bytes = await this.invoke("read_artifact_bytes", {
      projectPath,
      artifactId: result.artifact.id,
    });
    return new Blob(
      [(bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)) as unknown as BlobPart],
      {
        type: "application/pdf",
      },
    );
  }
  async invoke<Command extends DocumentCoreCommand>(
    command: Command,
    request: CommandRequest<Command>,
  ): Promise<CommandResponse<Command>> {
    const tauri = window.__TAURI_INTERNALS__;
    if (!tauri || typeof tauri.invoke !== "function") {
      throw new Error("DOCUMENT_CORE_UNAVAILABLE");
    }

    return await tauri.invoke<CommandResponse<Command>>(command, {
      request,
    });
  }
}
