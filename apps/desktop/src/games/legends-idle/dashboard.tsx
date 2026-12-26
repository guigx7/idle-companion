import type { ChampionSummary, Overview } from "@idle-companion/game-contracts";
import { useState } from "react";
import { Card, Loaded, Meter, Panel, Screen, Stats } from "@/components/common";
import { Picture } from "@/components/picture";
import { RecommendationList } from "@/components/recommendations";
import { Badge, type Tone } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/select";
import { ago, compact, duration, int, UNKNOWN } from "@/lib/format";
import { useGoals, useNow, useRecommendations } from "@/lib/queries";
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

const coin = (src: string) => <Picture src={src} size={20} className="[image-rendering:auto]" />;

export function Dashboard() {
  const overview = useOverview();
  const recommendations = useRecommendations();
  const objectives = useObjectives();
  const art = useArt();
  const { goals, update } = useGoals();
  const go = useUi((s) => s.go);
  const now = useNow();
  const [filter, setFilter] = useState("");
  return (
    <Loaded query={overview}>
      {(data) => {
        const { account } = data;
        const team = data.champions.filter((c) => c.team);
        const free = Math.max(0, (account.openSlots ?? 0) - team.length);
        const items = (recommendations.data ?? []).filter((t) => !filter || t.recommendation.championIds.includes(filter));
        const missions = data.missions.filter((m) => !m.mission.claimed).sort((a, b) => b.mission.progress / b.mission.target - a.mission.progress / a.mission.target);
        return (
          <Screen title="O que fazer agora"
            actions={
              <>
                <Select label="Objetivo" prefix="Objetivo" className="w-52" value={goals?.objective || "balanced"} options={objectives} onChange={(objective) => update({ objective })} />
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
              </div>
              <aside className="space-y-4">
                {team.length === 0 && <Panel title="Time"><p className="text-soft">O time aparece quando há uma caçada na tela do jogo.</p></Panel>}
                {team.map((c) => <TeamCard key={c.id} c={c} data={data} onOpen={() => go("champions", c.id)} />)}
                {free > 0 && (
                  <div className="rounded-xl border border-dashed border-line-strong px-5 py-4 text-soft">{free === 1 ? "1 vaga livre no time" : `${free} vagas livres no time`}</div>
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
