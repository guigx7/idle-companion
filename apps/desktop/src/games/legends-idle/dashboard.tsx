import type { ChampionSummary, Overview } from "@idle-companion/game-contracts";
import { useState } from "react";
import { Fact, Loaded, Meter, Note, Panel, Screen } from "@/components/common";
import { RecommendationList } from "@/components/recommendations";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/select";
import { ago, compact, duration, int, UNKNOWN } from "@/lib/format";
import { useGoals, useNow, useRecommendations } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { champion, useObjectives, useOverview, zone } from "./labels";

export function status(c: ChampionSummary, now: number): { text: string; tone: "good" | "bad" | "soft" } {
  const team = c.team;
  if (!team) return { text: "Fora do time", tone: "soft" };
  if (team.deadUntil > now) return { text: "Derrotado, voltando", tone: "bad" };
  if (!team.hunting) return { text: "Parado", tone: "bad" };
  if ((team.restUntil ?? 0) > now) return { text: "Descansando", tone: "soft" };
  return { text: "Caçando", tone: "good" };
}
const TONE = { good: "text-good", bad: "text-bad", soft: "text-soft" };

function Slot({ c, data }: { c: ChampionSummary; data: Overview }) {
  const go = useUi((s) => s.go);
  const now = useNow();
  const team = c.team!;
  const { text, tone } = status(c, now);
  return (
    <li className="border-t border-line py-3 first:border-0 first:pt-0">
      <div className="flex items-baseline justify-between gap-2">
        <button type="button" className="font-semibold hover:underline" onClick={() => go("champions", c.id)}>{champion(data.names, c.id)}</button>
        <span className={`text-[13px] ${TONE[tone]}`}>{text}</span>
      </div>
      <p className="mb-2 text-[13px] text-soft">Nível {c.level}{team.zoneId && ` em ${zone(data.names, team.zoneId)}`}</p>
      <div className="space-y-1.5">
        <Meter label="Vida" value={team.hp} max={team.maxHp} tone={team.hp / team.maxHp < 0.35 ? "bad" : "good"} />
        <Meter label="Experiência" value={team.xp} max={team.xpToLevel} />
      </div>
      <p className="mt-1.5 text-[13px] text-soft">
        {c.hoursToLevel !== null ? `Próximo nível em cerca de ${duration(c.hoursToLevel)}` : "Sem ritmo medido nesta zona"}
      </p>
    </li>
  );
}

export function Dashboard() {
  const overview = useOverview();
  const recommendations = useRecommendations();
  const objectives = useObjectives();
  const { goals, update } = useGoals();
  const go = useUi((s) => s.go);
  const [filter, setFilter] = useState("");
  return (
    <Loaded query={overview}>
      {(data) => {
        const team = data.champions.filter((c) => c.team);
        const free = Math.max(0, (data.account.openSlots ?? 0) - team.length);
        const items = (recommendations.data ?? []).filter((t) => !filter || t.recommendation.championIds.includes(filter));
        const seen = team[0]?.seenAt;
        return (
          <Screen title="O que fazer agora"
            actions={
              <div className="flex gap-3">
                <Select showLabel label="Objetivo" className="w-48" value={goals?.objective || "balanced"} options={objectives} onChange={(objective) => update({ objective })} />
                <Select showLabel label="Mostrar" className="w-44" value={filter} onChange={setFilter}
                  options={[["", "Conta inteira"], ...team.map((c) => [c.id, champion(data.names, c.id)] as const)]} />
              </div>
            }>
            <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_300px]">
              <div>
                {!data.knowledgeReady && (
                  <Panel className="mb-4 flex items-center justify-between gap-4">
                    <Note kind="warn">Sem a base de conhecimento, equipamentos, talentos e Ornn ficam sem cálculo.</Note>
                    <Button size="sm" onClick={() => go("knowledge")}>Baixar base</Button>
                  </Panel>
                )}
                <Loaded query={recommendations}>
                  {() => <RecommendationList highlight items={items} name={(id) => champion(data.names, id)} empty="Nenhuma melhoria encontrada com os dados atuais. A lista muda sozinha quando algo mudar no jogo." />}
                </Loaded>
              </div>
              <aside className="space-y-6">
                <Panel>
                  <h2 className="mb-3">Time</h2>
                  {team.length === 0 ? <p className="text-soft">O time aparece quando há uma caçada na tela do jogo.</p> : <ul>{team.map((c) => <Slot key={c.id} c={c} data={data} />)}</ul>}
                  {free > 0 && <p className="border-t border-line pt-3 text-warn">{free === 1 ? "1 vaga livre" : `${free} vagas livres`}</p>}
                  {seen && <p className="mt-2 text-[13px] text-soft">Lido {ago(seen)}</p>}
                </Panel>
                <Panel>
                  <h2 className="mb-3">Conta</h2>
                  <dl className="grid grid-cols-2 gap-3">
                    <Fact label="Ouro" title={int(data.account.gold)}>{compact(data.account.gold)}</Fact>
                    <Fact label="Poções de Vida">{int(data.potions)}</Fact>
                    <Fact label="Mochila">{data.account.bagSize === null ? UNKNOWN : `${int(data.account.bagUsed)} de ${int(data.account.bagSize)}`}</Fact>
                    <Fact label="Vagas no time">{int(data.account.openSlots)}</Fact>
                  </dl>
                </Panel>
                {data.missions.length > 0 && (
                  <Panel>
                    <h2 className="mb-3">Missões</h2>
                    <ul className="space-y-3">
                      {data.missions.filter((m) => !m.mission.claimed).slice(0, 6).map(({ label, mission }) => (
                        <li key={mission.id}>
                          <p className="mb-1 first-letter:uppercase">{label}</p>
                          <Meter label={label} value={mission.progress} max={mission.target} tone={mission.progress >= mission.target ? "good" : "steel"} />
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
