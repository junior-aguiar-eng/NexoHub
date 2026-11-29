/**
 * Salva um Blob via porta nativa/backend quando disponível (`saveOutputFile`)
 * ou dispara o fallback de download direto em navegador puro (`<a download>`).
 * Retorna `false` quando o usuário cancela o diálogo nativo sem erro.
 */
export async function saveOrDownloadBlob(
  saveOutputFile: ((req: { blob: Blob; fileName: string }) => Promise<boolean>) | undefined,
  blob: Blob,
  fileName: string,
): Promise<boolean> {
  if (saveOutputFile) {
    return saveOutputFile({ blob, fileName });
  }
  if (typeof document === "undefined") {
    return false;
  }
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  try {
    document.body.appendChild(link);
    link.click();
    return true;
  } finally {
    link.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
}
