/** Caminhos da aplicação independentes do ponto de montagem no domínio. */
export function withAppBase(path: string, base = import.meta.env.BASE_URL): string {
  return `${base.replace(/\/?$/, "/")}${path.replace(/^\/+/, "")}`;
}

export function withoutAppBase(pathname: string, base = import.meta.env.BASE_URL): string {
  const prefix = base.replace(/\/$/, "");
  if (!prefix) return pathname;
  if (pathname === prefix) return "/";
  return pathname.startsWith(`${prefix}/`) ? pathname.slice(prefix.length) : pathname;
}

export function navigateToAppPath(path: string, base = import.meta.env.BASE_URL): void {
  if (typeof window === "undefined") return;
  const target = withAppBase(path, base);
  if (window.location.pathname !== target || window.location.search || window.location.hash) {
    window.history.pushState({}, "", target);
  }
  window.dispatchEvent(new PopStateEvent("popstate"));
}

export function handleSpaLinkClick(
  path: string,
  onNavigate?: () => void,
  base = import.meta.env.BASE_URL,
) {
  return (event: {
    button: number;
    ctrlKey: boolean;
    metaKey: boolean;
    shiftKey: boolean;
    altKey: boolean;
    preventDefault: () => void;
  }): void => {
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) {
      return;
    }
    event.preventDefault();
    onNavigate?.();
    navigateToAppPath(path, base);
  };
}
