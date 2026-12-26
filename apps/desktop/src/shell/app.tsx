import type { Game, Profile } from "@idle-companion/game-contracts";
import { useQueryClient } from "@tanstack/react-query";
import { isTauri } from "@tauri-apps/api/core";
import { BookOpen, CircleAlert, Hammer, Map, Package, Plug, Search, Settings as Cog, Shield, Users, X, Zap, type LucideIcon } from "lucide-react";
import { type ComponentType, Suspense, useEffect, useState } from "react";
import { Mark } from "@/components/brand";
import { Empty, Loading } from "@/components/common";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/select";
import { TooltipProvider } from "@/components/ui/tooltip";
import { GAME_SCREENS, MODULES, type NavEntry } from "@/games/registry";
import { api, errorText } from "@/lib/api";
import { cn } from "@/lib/cn";
import { ago } from "@/lib/format";
import { useAction, useGames, useKnowledge, useNow, useProfile, useProfiles } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { Connection } from "./connection";
import { Knowledge } from "./knowledge";
import { Palette } from "./palette";
import { Settings } from "./settings";

export const ICONS: Record<string, LucideIcon> = {
  dashboard: Zap, champions: Users, inventory: Package, builds: Shield, craft: Hammer, hunts: Map,
  knowledge: BookOpen, connection: Plug, settings: Cog,
};
const SHELL: Record<string, ComponentType> = { connection: Connection, knowledge: Knowledge, settings: Settings };
const SHELL_NAV: NavEntry[] = [
  { id: "knowledge", label: "Conhecimento", needs: "wiki" }, { id: "connection", label: "Conexão" }, { id: "settings", label: "Configurações" },
];
const LIVE_MS = 60_000;
const OLD_KNOWLEDGE_MS = 14 * 86_400_000;
/** The macOS window has no title bar of its own: leave room for its three buttons. */
const MAC = isTauri() && navigator.userAgent.includes("Mac");

export function App() {
  const client = useQueryClient();
  const games = useGames();
  const profiles = useProfiles();
  const { screen, gameId, selectGame, go } = useUi();
  const profile = useProfile();
  const [searching, setSearching] = useState(false);

  useEffect(() => api.on("data-changed", () => {
    void client.invalidateQueries({ queryKey: ["player"] });
    void client.invalidateQueries({ queryKey: ["profiles"] });
  }), [client]);
  useEffect(() => {
    const first = games.data?.[0];
    if (!gameId && first) selectGame(first.descriptor.id);
  }, [games.data, gameId, selectGame]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== "k" || !(e.metaKey || e.ctrlKey)) return;
      e.preventDefault();
      setSearching((open) => !open);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const game = games.data?.find((g) => g.descriptor.id === gameId);
  if (games.isError) return <main className="p-8 pt-16"><Empty title="O app não conseguiu iniciar" icon={<CircleAlert />}>{errorText(games.error)}</Empty></main>;
  if (!games.data || !game || profiles.isPending) return <main><Loading /></main>;

  const Current = SHELL[screen] ?? MODULES[game.descriptor.id]?.screens[screen];
  const needsProfile = !SHELL[screen];
  const nav = [...GAME_SCREENS, ...SHELL_NAV].filter((e) => !e.needs || game.capabilities.includes(e.needs));
  return (
    <TooltipProvider delayDuration={250}>
      <div className="grid h-full grid-cols-[232px_minmax(0,1fr)]">
        <Sidebar game={game} games={games.data} nav={nav} />
        <div className="flex min-h-0 flex-col">
          <Header profile={profile} game={game} onSearch={() => setSearching(true)} />
          <main key={screen} className="scroll-thin min-h-0 flex-1 overflow-y-auto">
            {needsProfile && !profile ? <Welcome game={game} />
              : !Current ? <div className="p-8"><Empty title="Este jogo ainda não tem esta tela" action={<Button onClick={() => go("connection")}>Ver conexão</Button>}>O módulo de {game.descriptor.name} não oferece esta função.</Empty></div>
              : <Suspense fallback={<Loading />}><Current key={screen + (profile?.id ?? "")} /></Suspense>}
          </main>
        </div>
        <Palette open={searching} onClose={() => setSearching(false)} nav={nav} />
        <Notice />
      </div>
    </TooltipProvider>
  );
}

function Sidebar({ game, games, nav }: { game: Game; games: Game[]; nav: NavEntry[] }) {
  const { screen, go, selectGame } = useUi();
  const list = (entries: NavEntry[]) => (
    <ul className="space-y-0.5">
      {entries.map((e) => {
        const Icon = ICONS[e.id]!;
        const current = screen === e.id;
        return (
          <li key={e.id}>
            <button type="button" aria-current={current ? "page" : undefined} onClick={() => go(e.id)}
              className={cn("flex h-9 w-full items-center gap-2.5 rounded-md px-2.5 text-left transition-colors", current ? "bg-inset font-medium text-ink" : "text-soft hover:bg-inset/70 hover:text-ink")}>
              <Icon className="size-4 shrink-0" strokeWidth={current ? 2.25 : 1.75} /> {e.label}
            </button>
          </li>
        );
      })}
    </ul>
  );
  const isShell = (e: NavEntry) => SHELL[e.id] !== undefined;
  return (
    <nav aria-label="Principal" className="flex flex-col border-r border-line bg-base px-3 pb-3">
      <div data-tauri-drag-region className={cn("flex shrink-0 items-end gap-2 px-2.5 pb-4", MAC ? "h-24" : "h-16")}>
        <Mark className="pointer-events-none size-5" />
        <span className="pointer-events-none text-[15px] font-semibold tracking-[-0.03em]">Idle Companion</span>
      </div>
      <Select label="Jogo" className="mb-4 w-full" value={game.descriptor.id} onChange={selectGame} options={games.map((g) => [g.descriptor.id, g.descriptor.name] as const)} />
      {list(nav.filter((e) => !isShell(e)))}
      <div className="mt-auto border-t border-line pt-3">{list(nav.filter(isShell))}</div>
    </nav>
  );
}

function Header({ profile, game, onSearch }: { profile: Profile | undefined; game: Game; onSearch: () => void }) {
  const { selectProfile, go } = useUi();
  const profiles = (useProfiles().data ?? []).filter((p) => p.gameId === game.descriptor.id);
  const knowledge = useKnowledge();
  const now = useNow();
  const live = profile && !profile.isDemo && now - profile.lastSeenAt < LIVE_MS;
  const old = knowledge.data && now - knowledge.data.collectedAt > OLD_KNOWLEDGE_MS;
  return (
    <header data-tauri-drag-region className="flex h-14 shrink-0 items-center gap-3 border-b border-line bg-base px-8">
      {profile && <Select label="Perfil" className="h-8 w-52" value={profile.id} onChange={selectProfile} options={profiles.map((p) => [p.id, p.displayName] as const)} />}
      <button type="button" onClick={onSearch} className="flex h-8 w-60 items-center gap-2 rounded-md border border-line bg-card px-2.5 text-[13px] text-mute shadow-card transition-colors hover:border-line-strong">
        <Search className="size-3.5" /> Buscar
        <kbd className="ml-auto font-mono text-[12px]">{navigator.userAgent.includes("Mac") ? "⌘K" : "Ctrl K"}</kbd>
      </button>
      <div className="ml-auto flex shrink-0 items-center gap-2">
        {game.capabilities.includes("wiki") && !knowledge.isPending && (!knowledge.data || old) && (
          <button type="button" onClick={() => go("knowledge")}><Badge tone="warn">{knowledge.data ? "Base antiga" : "Base não baixada"}</Badge></button>
        )}
        <button type="button" onClick={() => go("connection")}>
          <Badge dot tone={live ? "good" : profile?.isDemo ? "accent" : "neutral"}>
            {!profile ? "Sem conexão" : profile.isDemo ? "Dados inventados de demonstração" : live ? "Ao vivo" : `Dados de ${ago(profile.lastSeenAt, now)}`}
          </Badge>
        </button>
      </div>
    </header>
  );
}

function Welcome({ game }: { game: Game }) {
  const { go, selectProfile } = useUi();
  const demo = useAction(async () => selectProfile(await api.ask({ command: "startDemo", gameId: game.descriptor.id })));
  return (
    <div className="relative flex min-h-full flex-col items-center justify-center overflow-hidden px-8 py-16 text-center">
      <div aria-hidden className="mesh absolute -inset-x-20 top-0 h-[70%]" />
      <div aria-hidden className="absolute inset-0 bg-linear-to-b from-transparent via-base/70 via-40% to-base to-75%" />
      <div className="relative">
        <Mark className="mx-auto mb-8 size-14" />
        <h1 className="mx-auto max-w-[16ch] text-[56px] leading-[56px] tracking-[-0.055em]">Saiba o que fazer agora em {game.descriptor.name}</h1>
        <p className="mx-auto mt-5 max-w-[52ch] text-[17px] leading-7 text-soft">
          O app lê o que o jogo já mostra no seu navegador e diz o que equipar, onde gastar pontos e onde caçar. Quem joga é você: ele nunca clica nem envia nada.
        </p>
        <div className="mt-8 flex justify-center gap-3">
          <Button variant="primary" className="h-11 px-5 text-[15px]" onClick={() => go("connection")}>Conectar o jogo</Button>
          <Button className="h-11 px-5 text-[15px]" disabled={demo.isPending} onClick={() => demo.mutate()}>Ver demonstração</Button>
        </div>
      </div>
    </div>
  );
}

const NOTICE_MS = 6000;
function Notice() {
  const { notice, clearNotice } = useUi();
  useEffect(() => {
    if (!notice || notice.bad) return;
    const timer = setTimeout(clearNotice, NOTICE_MS);
    return () => clearTimeout(timer);
  }, [notice, clearNotice]);
  return (
    <div aria-live="polite" className="fixed right-6 bottom-6 z-50 max-w-md">
      {notice && (
        <div className="flex animate-pop items-start gap-3 rounded-xl border border-line bg-card px-4 py-3 shadow-float">
          {notice.bad && <CircleAlert className="mt-0.5 size-4 shrink-0 text-bad" />}
          <span className="break-words">{notice.text}</span>
          <button type="button" aria-label="Fechar aviso" onClick={clearNotice}><X className="mt-0.5 size-4 text-mute hover:text-ink" /></button>
        </div>
      )}
    </div>
  );
}
