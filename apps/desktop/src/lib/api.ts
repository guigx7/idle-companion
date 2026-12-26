import type {
  FieldCoverage, Game, KnowledgeInfo, LogEntry, Profile, Request, SearchHit, SyncEvent, TrackedRecommendation,
} from "@idle-companion/game-contracts";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface Responses {
  games: Game[];
  profiles: Profile[];
  recommendations: TrackedRecommendation[];
  setRecommendationState: null;
  view: unknown;
  coverage: FieldCoverage[];
  events: SyncEvent[];
  setGoals: null;
  saveManual: null;
  import: string;
  export: string;
  deleteProfile: null;
  startDemo: string | null;
  knowledge: KnowledgeInfo | null;
  searchKnowledge: SearchHit[];
  logs: LogEntry[];
  preference: string | null;
  setPreference: null;
}
type Command = Request["command"];

export interface BridgeStatus {
  browsers: string[];
  installed: string[];
}

/** Browser fallback used only by `pnpm dev:web`. */
async function web(body: object): Promise<unknown> {
  const reply = await fetch("/__backend", { method: "POST", body: JSON.stringify(body) });
  const { ok, error } = (await reply.json()) as { ok?: unknown; error?: string };
  if (error) throw error;
  return ok ?? null;
}

const useWeb = import.meta.env.MODE === "web" && !isTauri();

export const api = {
  ask<C extends Command>(request: Extract<Request, { command: C }>): Promise<Responses[C]> {
    return (useWeb ? web({ request }) : invoke("request", { request })) as Promise<Responses[C]>;
  },
  syncKnowledge: (gameId: string) =>
    useWeb ? web({ syncKnowledge: gameId }) : invoke("sync_knowledge", { gameId }),
  bridgeStatus: () =>
    useWeb ? Promise.resolve<BridgeStatus>({ browsers: [], installed: [] }) : invoke<BridgeStatus>("bridge_status"),
  bridgeInstall: () => invoke<BridgeStatus>("bridge_install"),
  bridgeUninstall: () => invoke<BridgeStatus>("bridge_uninstall"),
  revealExtension: () => invoke<string>("reveal_extension"),
  saveExport: (profileId: string) => invoke<string>("save_export", { profileId }),
  openSite: async (url: string): Promise<void> => {
    if (useWeb) window.open(url, "_blank", "noopener");
    else await invoke("open_site", { url });
  },
  on<T>(event: string, handler: (payload: T) => void): () => void {
    if (!isTauri()) return () => undefined;
    const stop = listen<T>(event, (e) => handler(e.payload));
    return () => void stop.then((off) => off());
  },
};

export const errorText = (error: unknown): string =>
  typeof error === "string" ? error : error instanceof Error ? error.message : "Algo falhou. Tente de novo.";
