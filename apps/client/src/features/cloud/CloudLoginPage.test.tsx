import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { CloudAccountControl } from "./CloudAccountControl";
import { CloudAccountPage } from "./CloudAccountPage";
import { CloudLoginPage } from "./CloudLoginPage";

afterEach(() => {
  window.history.replaceState({}, "", "/");
  vi.useRealTimers();
  vi.restoreAllMocks();
});
it("conclui link web sem exigir vínculo Windows ou redirecionar ao loopback", async () => {
  window.history.replaceState({}, "", "/cloud/login?mode=signIn&oobCode=synthetic");
  const completeEmailLink = vi.fn(async () => {}),
    completeDesktop = vi.fn();
  const account = {
    status: async () => ({ enabled: false, identityAvailable: true }),
    signIn: vi.fn(),
    completeEmailLink,
    completeDesktop,
    signOut: vi.fn(),
    me: async () => ({ participantId: "p", admitted: true, emailVerified: true }),
    usage: vi.fn(),
    profile: async () => null,
  };
  render(<CloudLoginPage account={account} />);
  const email = screen.getByRole("textbox", { name: "E-mail" });
  await waitFor(() => expect(email).not.toBeDisabled());
  fireEvent.change(email, { target: { value: "person@example.invalid" } });
  fireEvent.click(screen.getByRole("button", { name: "Confirmar e-mail e entrar" }));
  await waitFor(() => expect(completeEmailLink).toHaveBeenCalledOnce());
  expect(completeDesktop).not.toHaveBeenCalled();
});

it("volta do link no mesmo navegador e conclui sozinho com o e-mail lembrado", async () => {
  window.history.replaceState({}, "", "/cloud/login?mode=signIn&oobCode=synthetic");
  const completeEmailLink = vi.fn(async () => {});
  const account = {
    status: async () => ({ enabled: false, identityAvailable: true }),
    signIn: vi.fn(),
    completeEmailLink,
    signOut: vi.fn(),
    me: async () => ({ participantId: "p", admitted: true, emailVerified: true }),
    usage: vi.fn(),
    profile: async () => null,
    rememberedEmail: () => "person@example.invalid",
  };
  render(<CloudLoginPage account={account} />);
  await waitFor(() => expect(completeEmailLink).toHaveBeenCalledOnce());
  expect(completeEmailLink).toHaveBeenCalledWith(
    "person@example.invalid",
    expect.stringContaining("oobCode=synthetic"),
  );
  expect(await screen.findByText("Você entrou na sua conta.")).toBeTruthy();
});

it("conclui link Desktop com rememberedEmail chamando completeDesktop em vez de parar em emailSent", async () => {
  const state = "a".repeat(64);
  const challenge = "b".repeat(64);
  const publicKey = "c".repeat(520);
  window.history.replaceState(
    {},
    "",
    `/cloud/login?mode=signIn&oobCode=synthetic&state=${state}&challenge=${challenge}&publicKey=${publicKey}&port=45123&method=emailLink`,
  );
  const completeEmailLink = vi.fn(async () => {});
  const completeDesktop = vi.fn(async () => {});
  const account = {
    status: async () => ({ enabled: false, identityAvailable: true }),
    signIn: vi.fn(),
    completeEmailLink,
    completeDesktop,
    signOut: vi.fn(),
    me: async () => ({ participantId: "p", admitted: true, emailVerified: true }),
    usage: vi.fn(),
    profile: async () => null,
    rememberedEmail: () => "person@example.invalid",
  };

  render(<CloudLoginPage account={account} />);

  await waitFor(() => expect(completeEmailLink).toHaveBeenCalledOnce());
  await waitFor(() => expect(completeDesktop).toHaveBeenCalledOnce());
  expect(completeDesktop).toHaveBeenCalledWith({
    state,
    challenge,
    publicKey,
    port: 45123,
    method: "emailLink",
  });
  expect(
    screen.queryByText("Enviamos um link de acesso para seu e-mail. Abra o link para continuar."),
  ).toBeNull();
  expect(await screen.findByText("Tudo pronto. Volte ao NexoHub para continuar.")).toBeTruthy();
});

it("links internos da conta e redirecionamento pós-login usam navegação SPA sem recarregar a página", async () => {
  const pushStateSpy = vi.spyOn(window.history, "pushState");
  const popstateListener = vi.fn();
  window.addEventListener("popstate", popstateListener);

  const assignSpy = vi.fn();
  const originalLocation = window.location;
  const mockAssign = () => {
    Object.defineProperty(window, "location", {
      configurable: true,
      value: Object.assign(
        Object.create(Object.getPrototypeOf(originalLocation)),
        originalLocation,
        {
          assign: assignSpy,
        },
      ),
    });
  };

  try {
    // 1. CloudAccountControl: clique normal em "Abrir minha conta" usa pushState + popstate
    const account = {
      status: async () => ({ enabled: false, identityAvailable: true }),
      signIn: vi.fn(),
      signOut: vi.fn(),
      me: async () => ({
        participantId: "p",
        email: "person@example.invalid",
        admitted: true,
        emailVerified: true,
      }),
      usage: vi.fn(async () => {
        throw new Error("no-usage");
      }),
      profile: async () => null,
    };
    const control = render(<CloudAccountControl account={account} />);
    fireEvent.click(screen.getByRole("button", { name: "Conta" }));
    const openAccountLink = await screen.findByRole("link", { name: "Abrir minha conta" });
    fireEvent.click(openAccountLink, { button: 0 });
    expect(pushStateSpy).toHaveBeenCalledWith({}, "", "/conta");
    expect(popstateListener).toHaveBeenCalled();
    expect(assignSpy).not.toHaveBeenCalled();
    control.unmount();

    // 2. CloudAccountPage: clique com Ctrl não intercepta; clique normal navega para /pdf
    pushStateSpy.mockClear();
    popstateListener.mockClear();
    const accountPage = render(<CloudAccountPage account={account} />);
    const backLink = await screen.findByRole("link", { name: "Voltar ao NexoHub" });
    fireEvent.click(backLink, { button: 0, ctrlKey: true });
    expect(pushStateSpy).not.toHaveBeenCalled();
    fireEvent.click(backLink, { button: 0 });
    expect(pushStateSpy).toHaveBeenCalledWith({}, "", "/pdf");
    expect(popstateListener).toHaveBeenCalled();
    expect(assignSpy).not.toHaveBeenCalled();
    accountPage.unmount();

    // 3. CloudLoginPage: após login web, timer navega via SPA sem window.location.assign
    window.history.replaceState({}, "", "/cloud/login?mode=signIn&oobCode=synthetic");
    mockAssign();
    vi.useFakeTimers({ shouldAdvanceTime: true });
    pushStateSpy.mockClear();
    popstateListener.mockClear();
    const loginAccount = {
      ...account,
      completeEmailLink: vi.fn(async () => {}),
      rememberedEmail: () => "person@example.invalid",
    };
    render(<CloudLoginPage account={loginAccount} />);
    await waitFor(() => expect(screen.getByText("Você entrou na sua conta.")).toBeTruthy());
    await vi.advanceTimersByTimeAsync(1250);
    expect(assignSpy).not.toHaveBeenCalled();
    expect(pushStateSpy).toHaveBeenCalledWith({}, "", "/pdf");
    expect(popstateListener).toHaveBeenCalled();
  } finally {
    window.removeEventListener("popstate", popstateListener);
    Object.defineProperty(window, "location", {
      configurable: true,
      value: originalLocation,
    });
  }
});
