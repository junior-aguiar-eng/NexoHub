import type { CapabilityId, CapabilityItem } from "@nexohub/contracts";
import { useCallback, useEffect, useState } from "react";
import { translate } from "@/i18n";
import type { DocumentCorePort } from "@/platform/document-core";

export const DEFAULT_CAPABILITIES: readonly CapabilityItem[] = [
  {
    id: "translation.neural",
    title: translate("capabilities.translation.title"),
    summary: translate("capabilities.translation.summary"),
    benefit: translate("capabilities.translation.benefit"),
    category: "translation",
    diskSizeBytes: 367001600, // ~350 MB
    status: "not_installed",
    isOptional: true,
  },
  {
    id: "ocr.vision",
    title: translate("capabilities.ocr.title"),
    summary: translate("capabilities.ocr.summary"),
    benefit: translate("capabilities.ocr.benefit"),
    category: "vision",
    diskSizeBytes: 157286400, // ~150 MB
    status: "not_installed",
    isOptional: true,
  },
  {
    id: "text.deep_review",
    title: translate("capabilities.review.title"),
    summary: translate("capabilities.review.summary"),
    benefit: translate("capabilities.review.benefit"),
    category: "review",
    diskSizeBytes: 188743680, // ~180 MB
    status: "not_installed",
    isOptional: true,
  },
  {
    id: "pdf.super_compress",
    title: translate("capabilities.compress.title"),
    summary: translate("capabilities.compress.summary"),
    benefit: translate("capabilities.compress.benefit"),
    category: "compression",
    diskSizeBytes: 41943040, // ~40 MB
    status: "not_installed",
    isOptional: true,
  },
  {
    id: "office.suite",
    title: translate("capabilities.office.title"),
    summary: translate("capabilities.office.summary"),
    benefit: translate("capabilities.office.benefit"),
    category: "office",
    diskSizeBytes: 293601280, // ~280 MB
    status: "not_installed",
    isOptional: true,
  },
];

export function useCapabilities(documentCore?: DocumentCorePort) {
  const [capabilities, setCapabilities] = useState<readonly CapabilityItem[]>(DEFAULT_CAPABILITIES);
  const [isLoading, setIsLoading] = useState(false);

  const refresh = useCallback(async () => {
    if (!documentCore) {
      setCapabilities(DEFAULT_CAPABILITIES);
      return;
    }
    setIsLoading(true);
    try {
      const res = await documentCore.invoke("list_capabilities", {});
      setCapabilities(res.capabilities);
    } catch {
      setCapabilities(DEFAULT_CAPABILITIES);
    } finally {
      setIsLoading(false);
    }
  }, [documentCore]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const install = useCallback(
    async (id: CapabilityId) => {
      if (documentCore) {
        await documentCore.invoke("install_capability", { capabilityId: id });
        await refresh();
      } else {
        throw new Error("CAPABILITY_NOT_FOUND");
      }
    },
    [documentCore, refresh],
  );

  const uninstall = useCallback(
    async (id: CapabilityId): Promise<number> => {
      if (documentCore) {
        const res = await documentCore.invoke("uninstall_capability", { capabilityId: id });
        await refresh();
        return res.freedBytes;
      } else {
        throw new Error("CAPABILITY_NOT_FOUND");
      }
    },
    [documentCore, refresh],
  );

  return {
    capabilities,
    isLoading,
    refresh,
    install,
    uninstall,
  };
}
