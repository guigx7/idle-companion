import type { Status } from "./protocol";

const state = document.querySelector<HTMLElement>("#state")!;
const detail = document.querySelector<HTMLElement>("#detail")!;
const toggle = document.querySelector<HTMLButtonElement>("#toggle")!;

async function render(): Promise<void> {
  const { paused } = await chrome.storage.local.get<{ paused?: boolean }>("paused");
  const { status } = await chrome.storage.session.get<{ status?: Status }>("status");
  toggle.textContent = paused ? "Retomar leitura" : "Pausar leitura";
  document.body.dataset.state = paused ? "paused" : status?.lastError ? "error" : status?.lastOk ? "on" : "waiting";
  if (paused) {
    state.textContent = "Leitura pausada";
    detail.textContent = "Nada é enviado ao app enquanto estiver pausada.";
  } else if (status?.lastError) {
    state.textContent = "Sem conexão com o app";
    detail.textContent = status.lastError;
  } else if (status?.lastOk) {
    state.textContent = "Conectado";
    detail.textContent = `Último envio às ${new Date(status.lastOk).toLocaleTimeString("pt-BR")}.`;
  } else {
    state.textContent = "Aguardando o jogo";
    detail.textContent = "Abra ou recarregue o Legends Idle nesta janela.";
  }
}

toggle.addEventListener("click", async () => {
  const { paused } = await chrome.storage.local.get<{ paused?: boolean }>("paused");
  await chrome.storage.local.set({ paused: !paused });
  await render();
});
chrome.storage.onChanged.addListener(() => void render());
void render();
