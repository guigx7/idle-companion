/** Service worker: owns the native messaging port, retries and the status shown in the popup. */
import { GAME_ID, HOST, type Snapshot, type Status } from "./protocol";

const ORIGIN = "https://legendsidle.lol";
const MAX_WAITING = 30;
const RETRY_MIN_MS = 2_000;
const RETRY_MAX_MS = 60_000;

let port: chrome.runtime.Port | null = null;
let waiting: Snapshot[] = [];
const inFlight = new Map<string, Snapshot>();
let retryMs = RETRY_MIN_MS;
let blockedUntil = 0;

async function setStatus(change: Partial<Status>): Promise<void> {
  const { status } = await chrome.storage.session.get<{ status?: Status }>("status");
  await chrome.storage.session.set({ status: { paused: false, ...status, ...change } });
}

async function isPaused(): Promise<boolean> {
  const { paused } = await chrome.storage.local.get<{ paused?: boolean }>("paused");
  return paused === true;
}

function connect(): chrome.runtime.Port {
  const next = chrome.runtime.connectNative(HOST);
  next.onMessage.addListener((reply: { ok?: boolean; eventId?: string; error?: string }) => {
    if (reply.eventId) inFlight.delete(reply.eventId);
    if (reply.ok) {
      retryMs = RETRY_MIN_MS;
      void setStatus({ lastOk: Date.now(), lastError: undefined });
    } else {
      void setStatus({ lastError: reply.error ?? "O app recusou os dados." });
    }
  });
  next.onDisconnect.addListener(() => {
    const reason = chrome.runtime.lastError?.message ?? "";
    port = null;
    // Unconfirmed snapshots go back to the queue; replays are ignored by event id.
    waiting = [...inFlight.values(), ...waiting].slice(-MAX_WAITING);
    inFlight.clear();
    blockedUntil = Date.now() + retryMs;
    retryMs = Math.min(retryMs * 2, RETRY_MAX_MS);
    void setStatus({
      lastError: /not found|forbidden/i.test(reason)
        ? "Ponte não instalada. Abra o Idle Companion e clique em Instalar ponte."
        : "A ponte com o app foi encerrada. Tentando de novo.",
    });
  });
  return next;
}

function drain(): void {
  if (Date.now() < blockedUntil) return;
  port ??= connect();
  for (const snapshot of waiting.splice(0)) {
    inFlight.set(snapshot.eventId, snapshot);
    try {
      port.postMessage(snapshot);
    } catch {
      waiting.push(snapshot);
      return;
    }
  }
}

/** The app keeps the unpacked folder up to date; pick a new version up when the browser is idle. */
async function reloadWhenUpdated(): Promise<void> {
  const onDisk = await (await fetch(chrome.runtime.getURL("manifest.json"), { cache: "no-store" })).json();
  if (onDisk.version !== chrome.runtime.getManifest().version) chrome.runtime.reload();
}
chrome.runtime.onStartup.addListener(() => void reloadWhenUpdated().catch(() => undefined));

chrome.runtime.onMessage.addListener((message: Snapshot, sender) => {
  if (sender.id !== chrome.runtime.id || sender.origin !== ORIGIN || message?.gameId !== GAME_ID) return;
  void isPaused().then((paused) => {
    if (paused) return;
    waiting.push(message);
    waiting = waiting.slice(-MAX_WAITING);
    drain();
  });
});
