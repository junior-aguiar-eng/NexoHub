import { describe, expect, it, vi } from "vitest";
import { handleSpaLinkClick, navigateToAppPath, withAppBase, withoutAppBase } from "./app-paths";

describe("caminhos de publicação", () => {
  it("preserva rotas e recursos na instalação raiz", () => {
    expect(withAppBase("/pdf", "/")).toBe("/pdf");
    expect(withAppBase("standard_fonts/", "/")).toBe("/standard_fonts/");
    expect(withoutAppBase("/juntar-pdf/", "/")).toBe("/juntar-pdf/");
  });
  it("mantém navegação e recursos dentro da subpasta", () => {
    expect(withAppBase("/pdf", "/hub/")).toBe("/hub/pdf");
    expect(withAppBase("/", "/hub/")).toBe("/hub/");
    expect(withAppBase("standard_fonts/", "/hub/")).toBe("/hub/standard_fonts/");
    expect(withAppBase("favicon-img.svg", "/hub/")).toBe("/hub/favicon-img.svg");
    expect(withAppBase("/img", "/hub")).toBe("/hub/img");
  });
  it("reconhece acesso direto e a raiz com ou sem barra", () => {
    expect(withoutAppBase("/hub/juntar-pdf/", "/hub/")).toBe("/juntar-pdf/");
    expect(withoutAppBase("/hub/", "/hub/")).toBe("/");
    expect(withoutAppBase("/hub", "/hub/")).toBe("/");
  });
  it("não confunde nomes que apenas começam pelo prefixo", () => {
    expect(withoutAppBase("/hub7/pdf", "/hub/")).toBe("/hub7/pdf");
    expect(withoutAppBase("/outro/pdf", "/hub/")).toBe("/outro/pdf");
  });

  it("navega via history.pushState e PopStateEvent respeitando teclas modificadoras", () => {
    const pushSpy = vi.spyOn(window.history, "pushState");
    const popSpy = vi.fn();
    window.addEventListener("popstate", popSpy);
    try {
      navigateToAppPath("/conta", "/hub/");
      expect(pushSpy).toHaveBeenCalledWith({}, "", "/hub/conta");
      expect(popSpy).toHaveBeenCalledOnce();

      pushSpy.mockClear();
      popSpy.mockClear();
      const preventDefault = vi.fn();
      handleSpaLinkClick("/pdf")({
        button: 0,
        ctrlKey: true,
        metaKey: false,
        shiftKey: false,
        altKey: false,
        preventDefault,
      });
      expect(preventDefault).not.toHaveBeenCalled();
      expect(pushSpy).not.toHaveBeenCalled();

      handleSpaLinkClick(
        "/pdf",
        undefined,
        "/",
      )({
        button: 0,
        ctrlKey: false,
        metaKey: false,
        shiftKey: false,
        altKey: false,
        preventDefault,
      });
      expect(preventDefault).toHaveBeenCalledOnce();
      expect(pushSpy).toHaveBeenCalledWith({}, "", "/pdf");
    } finally {
      window.removeEventListener("popstate", popSpy);
      pushSpy.mockRestore();
    }
  });
});
