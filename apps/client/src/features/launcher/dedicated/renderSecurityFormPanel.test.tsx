import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderSecurityFormPanel, type SecurityFormPanelProps } from "./renderSecurityFormPanel";

function createProps(overrides: Partial<SecurityFormPanelProps> = {}): SecurityFormPanelProps {
  const file = new File(["%PDF-1.4"], "documento.pdf", { type: "application/pdf" });
  return {
    toolId: "pdf-form-fill",
    files: [file],
    fileInputRef: { current: null },
    pdfPageCount: 1,
    firstPageThumb: "",
    allPageThumbnails: [],
    previewEpoch: 0,
    handlePreviewPageChange: vi.fn(),
    onOpenTool: vi.fn(),
    signaturePlacement: {
      page: 1,
      xPercent: 50,
      yPercent: 50,
      widthPercent: 25,
      heightPercent: 10,
    },
    setSignaturePlacement: vi.fn(),
    signatureImageBytes: undefined,
    setSignatureImageBytes: vi.fn(),
    signerName: "",
    setSignerName: vi.fn(),
    includeSignatureDate: true,
    setIncludeSignatureDate: vi.fn(),
    formPreviewPage: 1,
    setFormPreviewPage: vi.fn(),
    formOriginalOnly: true,
    formOriginalThumbnail: undefined,
    formPreview: {
      previewUrl: undefined,
      revision: undefined,
      pending: false,
      error: undefined,
      retry: vi.fn(),
    },
    formInputError: undefined,
    formFieldsFile: file,
    formFields: [],
    isLoadingFormFields: false,
    formValues: {},
    setFormValues: vi.fn(),
    formFlatten: false,
    setFormFlatten: vi.fn(),
    protectionStatus: {
      isProtected: false,
      needsPassword: false,
      hasPermissionsRestriction: false,
    },
    isCheckingProtection: false,
    unlockPassword: "",
    setUnlockPassword: vi.fn(),
    protectPassword: "",
    setProtectPassword: vi.fn(),
    protectConfirmPassword: "",
    setProtectConfirmPassword: vi.fn(),
    protectAlgorithm: "AES-256",
    setProtectAlgorithm: vi.fn(),
    protectAllowPrinting: true,
    setProtectAllowPrinting: vi.fn(),
    protectAllowCopying: true,
    setProtectAllowCopying: vi.fn(),
    protectAllowModifying: false,
    setProtectAllowModifying: vi.fn(),
    protectAllowAnnotating: false,
    setProtectAllowAnnotating: vi.fn(),
    protectAllowFillingForms: false,
    setProtectAllowFillingForms: vi.fn(),
    redactionPreserve: true,
    setRedactionPreserve: vi.fn(),
    redactionAreas: [],
    setRedactionAreas: vi.fn(),
    ...overrides,
  };
}

describe("renderSecurityFormPanel — navegação entre ferramentas sem hash", () => {
  beforeEach(() => {
    window.history.replaceState({}, "", "/");
  });

  it("chama onNavigateToTool('pdf-sign') ao clicar em 'Abrir no Assinador de PDF' sem alterar window.location.hash", () => {
    const onNavigateToTool = vi.fn();
    render(
      <div>
        {renderSecurityFormPanel(createProps({ toolId: "pdf-form-fill", onNavigateToTool }))}
      </div>,
    );

    fireEvent.click(screen.getByRole("button", { name: /Abrir no Assinador de PDF/i }));

    expect(onNavigateToTool).toHaveBeenCalledOnce();
    expect(onNavigateToTool).toHaveBeenCalledWith("pdf-sign");
    expect(window.location.hash).toBe("");
  });

  it("chama onNavigateToTool('pdf-compress') e onNavigateToTool('pdf-organize') sem alterar window.location.hash", () => {
    const onNavigateToTool = vi.fn();
    render(
      <div>{renderSecurityFormPanel(createProps({ toolId: "pdf-unlock", onNavigateToTool }))}</div>,
    );

    fireEvent.click(screen.getByRole("button", { name: /Ir para Comprimir PDF/i }));
    fireEvent.click(screen.getByRole("button", { name: /Ir para Organizar PDF/i }));

    expect(onNavigateToTool).toHaveBeenNthCalledWith(1, "pdf-compress");
    expect(onNavigateToTool).toHaveBeenNthCalledWith(2, "pdf-organize");
    expect(window.location.hash).toBe("");
  });
});
