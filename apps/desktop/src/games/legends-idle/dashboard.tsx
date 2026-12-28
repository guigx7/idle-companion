import type { ChampionSummary, Overview, TrackedRecommendation } from "@idle-companion/game-contracts";
import { useState } from "react";
import { type Mood, Robot } from "@/components/brand";
import { Card, Loaded, Meter, Panel, Screen, Stats } from "@/components/common";
import { Picture } from "@/components/picture";
import { RecommendationList } from "@/components/recommendations";
import { Badge, type Tone } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/select";
import { ago, compact, duration, int, LIVE_MS, UNKNOWN } from "@/lib/format";
import { useGoals, useNow, useProfile, useRecommendations } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { champion, useObjectives, useOverview, zone } from "./labels";
import { LevelRing, Portrait, useArt, ZoneArt } from "./shared";

export function status(c: ChampionSummary, now: number): { text: string; tone: Tone } {
  const team = c.team;
  if (!team) return { text: "Fora do time", tone: "neutral" };
  if (team.deadUntil > now) return { text: "Derrotado, voltando", tone: "bad" };
  if (!team.hunting) return { text: "Parado", tone: "warn" };
  if ((team.restUntil ?? 0) > now) return { text: "Descansando", tone: "neutral" };
  return { text: "Caçando", tone: "good" };
}

export function TeamCard({ c, data, onOpen }: { c: ChampionSummary; data: Overview; onOpen: () => void }) {
  const now = useNow();
  const team = c.team!;
  const { text, tone } = status(c, now);
  return (
    <Card className="relative overflow-hidden transition-colors hover:border-line-strong">
      <ZoneArt id={team.zoneId} className="h-20" />
      <span aria-hidden className="absolute inset-x-0 top-0 h-20 bg-linear-to-b from-transparent to-card" />
      <div className="relative -mt-9 px-5 pb-5">
        <div className="flex items-end gap-3.5">
          <LevelRing c={c} />
          <div className="min-w-0 flex-1 pb-1">
            <button type="button" className="block max-w-full truncate text-[16px] leading-6 font-semibold tracking-[-0.02em] after:absolute after:inset-0" onClick={onOpen}>{champion(data.names, c.id)}</button>
            <span className="block truncate text-[13px] text-mute">{team.zoneId ? zone(data.names, team.zoneId) : "Na Fonte"}</span>
          </div>
          <Badge tone={tone} dot className="mb-1.5">{text}</Badge>
        </div>
        <Meter className="mt-4" label="Vida" value={team.hp} max={team.maxHp} tone={team.hp / team.maxHp < 0.35 ? "bad" : "good"} />
        <div className="mt-2.5 flex justify-between text-[13px] text-mute">
          <span>{c.hoursToLevel !== null ? `Nível ${c.level + 1} em ${duration(c.hoursToLevel)}` : "Sem ritmo medido"}</span>
          {c.rate && <span className="text-soft">{compact(c.rate.xpPerHour)} XP/h</span>}
        </div>
      </div>
    </Card>
  );
}

/** How close each champion is to a set that lasts, and what to look for next. */
function TeamBuilds({ team, data, onOpen }: { team: ChampionSummary[]; data: Overview; onOpen: (id: string) => void }) {
  return (
    <Panel title="Builds do time" aside="Itens que vão ficar" className="p-0">
      <ul>
        {team.map((c) => {
          const lasting = Object.values(c.outlooks).filter((o) => o?.lasts).length;
          return (
            <li key={c.id} className="border-t border-line first:border-0">
              <button type="button" onClick={() => onOpen(c.id)} className="flex w-full items-center gap-4 px-5 py-3.5 text-left transition-colors hover:bg-inset/60">
                <Portrait id={c.id} size={36} />
                <span className="min-w-0 flex-1">
                  <span className="block font-medium">{champion(data.names, c.id)}</span>
                  <span className="block text-[13px] text-mute">{c.gearOutdated ? "Os itens mudaram: abra a mochila no jogo (tecla I)" : c.chase.length ? `Procure ${c.chase.map((t) => t.name).join(", ")}` : "Nada da build cai nas zonas abertas ainda"}</span>
                </span>
                <span className="flex shrink-0 gap-1" role="img" aria-label={`${lasting} de ${SLOTS} itens vão ficar`}>
                  {Array.from({ length: SLOTS }, (_, i) => <span key={i} className={i < lasting ? "size-2.5 bg-good" : "size-2.5 bg-line-strong"} />)}
                </span>
                <span className="w-9 text-right font-medium">{lasting}/{SLOTS}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}

/** What the companion says: one sentence about the whole account. */
function speak(items: TrackedRecommendation[] | undefined, idleFor: number, seen: string): { mood: Mood; text: string } {
  if (idleFor > LIVE_MS) return { mood: "asleep", text: `Última leitura ${seen}. Abra a aba do jogo para eu conferir como está.` };
  const open = (items ?? []).filter((t) => t.state === "open");
  const urgent = open.filter((t) => t.recommendation.priority === "critical").length;
  if (urgent > 0) return { mood: "alert", text: urgent === 1 ? "Tem uma coisa urgente. Comece por ela." : `Tem ${urgent} coisas urgentes. Comece por elas.` };
  if (open.length === 0) return { mood: "calm", text: "Tudo em ordem. Eu aviso quando algo mudar." };
  return { mood: "busy", text: open.length === 1 ? "Só uma coisa vale a pena agora." : `${open.length} coisas valem a pena, da mais importante para a menos.` };
}

/** Six items and the boots. */
const SLOTS = 7;
const coin = (src: string) => <Picture src={src} size={20} className="[image-rendering:auto]" />;

export function Dashboard() {
  const overview = useOverview();
  const recommendations = useRecommendations();
  const objectives = useObjectives();
  const art = useArt();
  const { goals, update } = useGoals();
  const go = useUi((s) => s.go);
  const now = useNow();
  const profile = useProfile();
  const [filter, setFilter] = useState("");
  return (
    <Loaded query={overview}>
      {(data) => {
        const { account } = data;
        const team = data.champions.filter((c) => c.team);
        const free = Math.max(0, (account.openSlots ?? 0) - team.length);
        const items = (recommendations.data ?? []).filter((t) => !filter || t.recommendation.championIds.includes(filter));
        const missions = data.missions.filter((m) => !m.mission.claimed).sort((a, b) => b.mission.progress / b.mission.target - a.mission.progress / a.mission.target);
        const demo = profile?.isDemo;
        const { mood, text } = speak(recommendations.data, profile && !demo ? now - profile.lastSeenAt : 0, ago(profile?.lastSeenAt, now));
        return (
          <Screen title="O que fazer agora" lead={text} figure={<Robot mood={mood} />}
            actions={
              <>
                <Select label="Objetivo" prefix="Objetivo" className="w-64" value={goals?.objective || "balanced"} options={objectives} onChange={(objective) => update({ objective })} />
                <Select label="Mostrar" className="w-48" value={filter} onChange={setFilter}
                  options={[["", "Conta inteira"], ...team.map((c) => [c.id, champion(data.names, c.id), <Portrait key={c.id} id={c.id} size={21} />] as const)]} />
              </>
            }>
            <Stats items={[
              { label: "Ouro", value: compact(account.gold), title: int(account.gold), icon: coin("stat/Gold") },
              { label: "Poções de Vida", value: int(data.potions), icon: coin("item/health-potion") },
              { label: "Mochila", value: account.bagSize === null ? UNKNOWN : <>{int(account.bagUsed)}<span className="text-mute"> / {int(account.bagSize)}</span></>, icon: coin("item/runic-compass-gear") },
              { label: "Time", value: account.openSlots === null ? int(team.length) : <>{team.length}<span className="text-mute"> / {account.openSlots}</span></>, icon: coin("stat/Attack_damage") },
            ]} />
            <div className="mt-6 grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_332px]">
              <div className="space-y-4">
                {!data.knowledgeReady && (
                  <Card className="flex items-center justify-between gap-4 p-5">
                    <p>Sem a base de conhecimento, equipamentos, talentos e Ornn ficam sem cálculo.</p>
                    <Button variant="primary" size="sm" onClick={() => go("knowledge")}>Baixar base</Button>
                  </Card>
                )}
                <Loaded query={recommendations}>
                  {() => <RecommendationList highlight items={items} art={art} empty="Nenhuma melhoria encontrada com os dados atuais. A lista muda sozinha quando algo mudar no jogo." />}
                </Loaded>
                {data.knowledgeReady && team.some((c) => c.worn.length > 0) && <TeamBuilds team={team} data={data} onOpen={(id) => go("champions", id)} />}
              </div>
              <aside className="space-y-4">
                {team.length === 0 && <Panel title="Time"><p className="text-soft">O time aparece quando há uma caçada na tela do jogo.</p></Panel>}
                {team.map((c) => <TeamCard key={c.id} c={c} data={data} onOpen={() => go("champions", c.id)} />)}
                {free > 0 && (
                  <div className="rounded-xl border border-dashed border-line-strong px-5 py-4 text-soft">{free === 1 ? "1 vaga livre no time" : `${free} vagas livres no time`}</div>
                )}
                {data.day.length > 0 && (
                  <Panel title="Últimas 24 horas">
                    <ul className="space-y-3">
                      {data.day.map((d) => (
                        <li key={d.championId} className="flex items-center gap-3">
                          <Portrait id={d.championId} size={30} />
                          <span className="min-w-0 flex-1"><span className="block truncate font-medium">{champion(data.names, d.championId)}</span><span className="block text-[13px] text-mute">{duration(d.hours)} de caçada</span></span>
                          <span className="font-medium">{compact(d.xp)} XP</span>
                        </li>
                      ))}
                    </ul>
                  </Panel>
                )}
                {missions.length > 0 && (
                  <Panel title="Missões" aside={team[0]?.seenAt && `Lido ${ago(team[0].seenAt, now)}`}>
                    <ul className="space-y-4">
                      {missions.slice(0, 5).map(({ label, mission }) => (
                        <li key={mission.id}>
                          <div className="mb-1.5 flex justify-between gap-3"><span className="first-letter:uppercase">{label}</span><span className="text-mute">{Math.min(100, Math.floor((mission.progress / mission.target) * 100))}%</span></div>
                          <Meter label={label} value={mission.progress} max={mission.target} tone={mission.progress >= mission.target ? "good" : "ink"} />
                        </li>
                      ))}
                    </ul>
                  </Panel>
                )}
              </aside>
            </div>
          </Screen>
        );
      }}
    </Loaded>
  );
}
