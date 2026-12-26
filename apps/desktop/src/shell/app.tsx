import type { Game, Profile } from "@idle-companion/game-contracts";
import { useQueryClient } from "@tanstack/react-query";
import { BookOpen, Crosshair, Hammer, ListChecks, type LucideIcon, Package, Plug, Settings as Cog, Shield, Users, X } from "lucide-react";
import { type ComponentType, Suspense, useEffect } from "react";
import { Empty, Loading } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/select";
import { GAME_SCREENS, MODULES, type NavEntry } from "@/games/registry";
import { api, errorText } from "@/lib/api";
import { cn } from "@/lib/cn";
import { ago } from "@/lib/format";
import { useAction, useGames, useKnowledge, useNow, useProfile, useProfiles } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { Connection } from "./connection";
import { Knowledge } from "./knowledge";
import { Settings } from "./settings";

const ICONS: Record<string, LucideIcon> = {
  dashboard: ListChecks, champions: Users, inventory: Package, builds: Shield, craft: Hammer, hunts: Crosshair,
  knowledge: BookOpen, connection: Plug, settings: Cog,
};
const SHELL: Record<string, ComponentType> = { connection: Connection, knowledge: Knowledge, settings: Settings };
const SHELL_NAV: NavEntry[] = [
  { id: "knowledge", label: "Conhecimento", needs: "wiki" }, { id: "connection", label: "Conexão" }, { id: "settings", label: "Configurações" },
];
const LIVE_MS = 60_000;
const OLD_KNOWLEDGE_MS = 14 * 86_400_000;

export function App() {
  const client = useQueryClient();
  const games = useGames();
  const profiles = useProfiles();
  const { screen, gameId, selectGame, go } = useUi();
  const profile = useProfile();

  useEffect(() => api.on("data-changed", () => {
    void client.invalidateQueries({ queryKey: ["player"] });
    void client.invalidateQueries({ queryKey: ["profiles"] });
  }), [client]);
  useEffect(() => {
    const first = games.data?.[0];
    if (!gameId && first) selectGame(first.descriptor.id);
  }, [games.data, gameId, selectGame]);

  const game = games.data?.find((g) => g.descriptor.id === gameId);
  if (games.isError) return <main className="p-8"><Empty title="O app não conseguiu iniciar">{errorText(games.error)}</Empty></main>;
  if (!games.data || !game || profiles.isPending) return <main className="p-8"><Loading /></main>;

  const module = MODULES[game.descriptor.id];
  const Current = SHELL[screen] ?? module?.screens[screen];
  const needsProfile = !SHELL[screen];
  return (
    <div className="grid h-full grid-cols-[208px_minmax(0,1fr)]">
      <Sidebar game={game} games={games.data} />
      <div className="flex min-h-0 flex-col">
        <Header profile={profile} game={game} Focus={module?.Header} />
        <main className="scroll-thin min-h-0 flex-1 overflow-y-auto">
          {needsProfile && !profile ? <Welcome game={game} />
            : !Current ? <div className="px-8"><Empty title="Este jogo ainda não tem esta tela" action={<Button onClick={() => go("connection")}>Ver conexão</Button>}>O módulo de {game.descriptor.name} não oferece esta função.</Empty></div>
            : <Suspense fallback={<div className="px-8"><Loading /></div>}><Current key={screen + (profile?.id ?? "")} /></Suspense>}
        </main>
      </div>
      <Notice />
    </div>
  );
}

function Sidebar({ game, games }: { game: Game; games: Game[] }) {
  const { screen, go, selectGame } = useUi();
  const visible = (entries: NavEntry[]) => entries.filter((e) => !e.needs || game.capabilities.includes(e.needs));
  const item = (e: NavEntry) => {
    const Icon = ICONS[e.id]!;
    return (
      <li key={e.id}>
        <button type="button" aria-current={screen === e.id ? "page" : undefined} onClick={() => go(e.id)}
          className={cn("flex w-full items-center gap-3 rounded-md px-3 py-2 text-left", screen === e.id ? "bg-raised text-ink" : "text-soft hover:text-ink")}>
          <Icon className={cn("size-4 shrink-0", screen === e.id && "text-brass")} /> {e.label}
        </button>
      </li>
    );
  };
  return (
    <nav aria-label="Principal" className="flex flex-col gap-5 border-r border-line p-3">
      <Select label="Jogo" value={game.descriptor.id} onChange={selectGame} options={games.map((g) => [g.descriptor.id, g.descriptor.name] as const)} />
      <ul className="space-y-0.5">{visible(GAME_SCREENS).map(item)}</ul>
      <ul className="mt-auto space-y-0.5">{visible(SHELL_NAV).map(item)}</ul>
    </nav>
  );
}

function Header({ profile, game, Focus }: { profile: Profile | undefined; game: Game; Focus: ComponentType | undefined }) {
  const { selectProfile, go } = useUi();
  const profiles = (useProfiles().data ?? []).filter((p) => p.gameId === game.descriptor.id);
  const knowledge = useKnowledge();
  const now = useNow();
  const live = profile && !profile.isDemo && now - profile.lastSeenAt < LIVE_MS;
  const old = knowledge.data && now - knowledge.data.collectedAt > OLD_KNOWLEDGE_MS;
  return (
    <header className="flex h-14 shrink-0 items-center gap-5 border-b border-line px-8 text-[13px]">
      {profile && <Select label="Perfil" className="w-52" value={profile.id} onChange={selectProfile} options={profiles.map((p) => [p.id, p.displayName] as const)} />}
      {profile && <Suspense>{Focus && <Focus />}</Suspense>}
      <div className="ml-auto flex shrink-0 items-center gap-5">
        <button type="button" onClick={() => go("connection")} className="flex items-center gap-2 hover:underline">
          <span aria-hidden className={cn("size-2 rounded-full", live ? "bg-good" : profile?.isDemo ? "bg-steel" : "bg-warn")} />
          {!profile ? "Sem conexão" : profile.isDemo ? "Dados inventados de demonstração" : live ? "Ao vivo" : `Desconectado, dados de ${ago(profile.lastSeenAt, now)}`}
        </button>
        {game.capabilities.includes("wiki") && (
          <button type="button" onClick={() => go("knowledge")} className={cn("hover:underline", knowledge.data && !old ? "text-soft" : "text-warn")}>
            {knowledge.isPending ? "" : !knowledge.data ? "Base não baixada" : `Base de ${ago(knowledge.data.collectedAt, now)}`}
          </button>
        )}
      </div>
    </header>
  );
}

function Welcome({ game }: { game: Game }) {
  const { go, selectProfile } = useUi();
  const demo = useAction(async () => selectProfile(await api.ask({ command: "startDemo", gameId: game.descriptor.id })));
  return (
    <div className="flex min-h-full max-w-[760px] flex-col justify-center px-12 py-16">
      <h1 className="text-[52px] leading-[0.98] font-[760] [font-stretch:72%]">Saiba o que fazer agora em {game.descriptor.name}</h1>
      <p className="mt-5 max-w-[58ch] text-[16px] text-soft">
        O Idle Companion lê o que o jogo já mostra no seu navegador e diz o que equipar, onde gastar pontos, quando ir ao Ornn e onde caçar. Quem joga é você: ele nunca clica nem envia nada.
      </p>
      <div className="mt-7 flex gap-3">
        <Button variant="primary" onClick={() => go("connection")}><Plug /> Conectar o jogo</Button>
        <Button disabled={demo.isPending} onClick={() => demo.mutate()}>Ver demonstração</Button>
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
        <div className={cn("flex items-start gap-3 rounded-md border bg-raised px-4 py-3 shadow-xl shadow-black/40", notice.bad ? "border-bad" : "border-line")}>
          <span className="break-words">{notice.text}</span>
          <button type="button" aria-label="Fechar aviso" onClick={clearNotice}><X className="mt-0.5 size-4 text-soft" /></button>
        </div>
      )}
    </div>
  );
}
