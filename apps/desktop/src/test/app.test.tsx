import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useUi } from "@/lib/store";
import { App } from "@/shell/app";
import { createBackend } from "./backend";

const backend = vi.hoisted(() => ({ current: null as unknown as { ask: ReturnType<typeof vi.fn<(request: unknown) => Promise<unknown>>> } }));
vi.mock("@/lib/api", async (original) => ({
  ...(await original<object>()),
  api: {
    ask: (r: unknown) => backend.current.ask(r),
    on: () => () => undefined,
    bridgeStatus: async () => ({ browsers: ["Chrome"], installed: [] }),
  },
}));

function start(options?: Parameters<typeof createBackend>[0]) {
  backend.current = createBackend(options) as never;
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<QueryClientProvider client={client}><App /></QueryClientProvider>);
  return userEvent.setup();
}
const nav = (name: string) => screen.findByRole("button", { name });
const choose = async (user: ReturnType<typeof userEvent.setup>, label: string, option: string | RegExp) => {
  await user.click(await screen.findByRole("combobox", { name: label }));
  await user.click(await screen.findByRole("option", { name: option }));
};

beforeEach(() => useUi.setState({ screen: "dashboard", profileId: null, gameId: null, championId: null, notice: null }));

describe("app", () => {
  it("starts empty and opens a clearly labelled demo", async () => {
    const user = start({ profiles: [] });
    await user.click(await nav("Ver demonstração"));
    expect(await screen.findByText("Dados inventados de demonstração")).toBeTruthy();
    expect(await screen.findByText("Equipe o Machado")).toBeTruthy();
  });

  it("navigation follows the capabilities of the selected game", async () => {
    const user = start();
    expect(await nav("Ornn")).toBeTruthy();
    await choose(user, "Jogo", "Cookie Idle");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Ornn" })).toBeNull());
    expect(await screen.findByText("Saiba o que fazer agora em Cookie Idle")).toBeTruthy();
  });

  it("switches profiles", async () => {
    const user = start();
    await choose(user, "Perfil", "Conta reserva");
    await waitFor(() => expect(backend.current.ask).toHaveBeenCalledWith({ command: "recommendations", profileId: "p2" }));
  });

  it("filters, completes and re-prioritises actions", async () => {
    const user = start();
    await choose(user, "Mostrar", "Yasuo");
    await waitFor(() => expect(screen.queryByText("Equipe o Machado")).toBeNull());
    await user.click(await nav("Marcar como feita"));
    expect(await screen.findByText("Nada pendente")).toBeTruthy();
    await choose(user, "Objetivo", "Ouro");
    await waitFor(() => expect(backend.current.ask).toHaveBeenCalledWith(expect.objectContaining({ command: "setGoals", goals: expect.objectContaining({ objective: "gold" }) })));
  });

  it("groups the inventory by destination, compares two items and filters", async () => {
    const user = start();
    await user.click(await nav("Inventário"));
    await user.click(await screen.findByRole("button", { name: "Espada C" }));
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("combobox", { name: "Comparar com" }));
    await user.click(await screen.findByRole("option", { name: /Machado A/ }));
    expect(await within(dialog).findByText("+20%")).toBeTruthy();
    expect(within(dialog).getByText("-10%")).toBeTruthy();
    await user.keyboard("{Escape}");
    await choose(user, "Tranca", "Trancados");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Machado A" })).toBeNull());
    expect(screen.getByRole("button", { name: "Runa C" })).toBeTruthy();
  });

  it("shows builds, talents with blockers, and a simulator that never leaves the app", async () => {
    const user = start();
    await user.click(await nav("Builds"));
    expect(await screen.findByText(/Passiva do Machado/)).toBeTruthy();
    await user.click(screen.getByRole("tab", { name: "Próximos talentos" }));
    expect(await within(screen.getByRole("tabpanel")).findByText("Agora")).toBeTruthy();
    expect(screen.getByText(/Precisa de 6 pontos/)).toBeTruthy();
    await user.click(screen.getByRole("tab", { name: "Simulador" }));
    const node = await screen.findByRole("button", { name: /Corte/ });
    await user.click(node);
    expect(await screen.findByText("5 de 6")).toBeTruthy();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: /Fúria/ }).disabled).toBe(true);
    await user.click(screen.getByRole("button", { name: "Desfazer" }));
    expect(await screen.findByText("4 de 6")).toBeTruthy();
  });

  it("never asks for essences and saves the gold reserve", async () => {
    const user = start();
    await user.click(await nav("Ornn"));
    expect(await screen.findByText(/O app lê tudo sozinho/)).toBeTruthy();
    await user.type(screen.getByLabelText(/Reserva/), "1.500{Enter}");
    await waitFor(() => expect(backend.current.ask).toHaveBeenCalledWith(expect.objectContaining({ command: "setGoals", goals: expect.objectContaining({ reserves: { gold: 1500 } }) })));
  });

  it("tells what stays, what leaves and when a reading is old", async () => {
    const user = start();
    expect(await screen.findByText("2 coisas valem a pena, da mais importante para a menos.")).toBeTruthy();
    expect(screen.getByText("Últimas 24 horas")).toBeTruthy();
    expect(screen.getAllByRole("img", { name: "0 de 7 itens vão ficar" })).toHaveLength(2);
    await user.click(screen.getAllByRole("button", { name: "Yone" })[0]!);
    expect(await screen.findByText("Vão ser trocados")).toBeTruthy();
    expect(screen.getByText(/um lendário toma o lugar dele/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Todos" }));
    await user.click(await screen.findByRole("button", { name: "Yasuo" }));
    expect(await screen.findByText("Mudou no jogo")).toBeTruthy();
    await user.click(await nav("Ornn"));
    expect(await screen.findByText("Não gaste nestes")).toBeTruthy();
  });

  it("opens any screen from the keyboard", async () => {
    const user = start();
    await nav("Ornn");
    await user.keyboard("{Meta>}k{/Meta}");
    await user.type(await screen.findByRole("combobox", { name: "Buscar" }), "caça{Enter}");
    expect(await screen.findByRole("heading", { name: "Caçadas" })).toBeTruthy();
  });

  it("remembers the chosen theme", async () => {
    const user = start();
    await user.click(await nav("Configurações"));
    await user.click(await screen.findByRole("radio", { name: "Escuro" }));
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(localStorage.getItem("theme")).toBe("dark");
  });

  it("keeps measured and estimated hunts apart", async () => {
    const user = start();
    await user.click(await nav("Caçadas"));
    expect(await screen.findByText("900 a 2.400")).toBeTruthy();
    expect(screen.getByText("Estimado, do mínimo ao máximo")).toBeTruthy();
    expect(screen.getByRole("img", { name: /XP por hora, por sessão/ })).toBeTruthy();
  });

  it("explains a rejected import", async () => {
    const user = start();
    await user.click(await nav("Conexão"));
    await user.upload(await screen.findByLabelText("Arquivo para importar"), new File(["{}"], "x.json", { type: "application/json" }));
    expect(await screen.findByText(/não é uma exportação válida/)).toBeTruthy();
  });

  it("reports a broken backend instead of staying blank", async () => {
    backend.current = { ask: vi.fn().mockRejectedValue("Banco indisponível.") };
    render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><App /></QueryClientProvider>);
    expect(await screen.findByText("Banco indisponível.")).toBeTruthy();
  });
});
