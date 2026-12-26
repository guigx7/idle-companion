import type { HuntPlan, HuntView, Names, SessionView, ZoneFit, ZoneOption } from "@idle-companion/game-contracts";
import { Map } from "lucide-react";
import { useState } from "react";
import { Columns } from "@/components/charts";
import { Card, cell, Empty, Loaded, Note, NumberField, Panel, Screen, Table } from "@/components/common";
import { Badge, type Tone } from "@/components/ui/badge";
import { Segmented } from "@/components/ui/segmented";
import { cn } from "@/lib/cn";
import { compact, dateTime, dec, duration, int } from "@/lib/format";
import { useGoals, useView } from "@/lib/queries";
import { champion, zone } from "./labels";
import { ChampionPicker, useChampion, ZoneArt } from "./shared";

const FIT: Record<ZoneFit, [string, Tone]> = { locked: ["Fechada", "neutral"], dangerous: ["Acima do nível", "warn"], ideal: ["Ideal", "good"], too_easy: ["Fácil demais", "neutral"] };
const METRICS = [["xp", "XP"], ["gold", "Ouro"], ["kills", "Abates"]] as const;
type Metric = (typeof METRICS)[number][0];
const UNIT: Record<Metric, string> = { xp: "XP/h", gold: "ouro/h", kills: "abates/h" };
const rate = (s: SessionView, m: Metric) => ({ xp: s.xpPerHour, gold: s.goldPerHour, kills: s.killsPerHour })[m];

export function Hunts() {
  const query = useView<HuntView>("hunts");
  const { id } = useChampion();
  const { goals, update } = useGoals();
  const [metric, setMetric] = useState<Metric>("xp");
  return (
    <Screen title="Caçadas" lead="Números medidos nas suas sessões, separados do que é estimativa." actions={<><ChampionPicker /><Segmented label="Medida" value={metric} onChange={setMetric} options={METRICS} /></>}>
      <Loaded query={query}>
        {(data) => {
          const plan = data.plans.find((p) => p.championId === id);
          const sessions = data.sessions.filter((s) => s.session.actorId === id);
          return (
            <div className="space-y-6">
              {plan ? <Zones plan={plan} metric={metric} /> : <Note>Este campeão está fora do time. Marque-o como prioridade em Configurações para comparar zonas.</Note>}
              {sessions.length === 0 ? (
                <Empty title="Nenhuma sessão medida" icon={<Map />}>Deixe a aba do jogo aberta com {champion(data.names, id ?? "")} caçando. Fora de foco, o app mede só o XP; em foco, também ouro, abates e poções.</Empty>
              ) : <Sessions sessions={sessions} metric={metric} names={data.names} />}
              <Card className="flex flex-wrap items-center justify-between gap-x-10 gap-y-4 p-6">
                <div className="max-w-[56ch]"><h2>Tempo longe do jogo</h2><p className="text-soft">Usado para avisar quando as poções não duram até você voltar. O jogo conta no máximo 12 h.</p></div>
                <div className="w-56"><NumberField label="Horas que a caçada precisa aguentar" suffix="h" value={goals?.afkHours} onSave={(afkHours) => update({ afkHours })} /></div>
              </Card>
            </div>
          );
        }}
      </Loaded>
    </Screen>
  );
}

function Sessions({ sessions, metric, names }: { sessions: SessionView[]; metric: Metric; names: Names }) {
  const points = [...sessions].reverse().slice(-40).flatMap((s) => {
    const value = rate(s, metric);
    if (value === null) return [];
    const at = s.session.startedAt;
    return [{ key: String(at), label: dateTime(at).slice(0, 5), value, detail: [zone(names, s.session.placeId), dateTime(at), duration(s.hours)] }];
  });
  const label = METRICS.find(([m]) => m === metric)![1];
  return (
    <>
      {/* One bar says less than the table right below it. */}
      {points.length > 1 && <Panel title={`${label} por hora, por sessão`}><Columns points={points} unit={UNIT[metric]} title={`${label} por hora, por sessão`} /></Panel>}
      <Table head={["Sessão", "Zona", "Duração", "XP/h", "Ouro/h", "Abates/h", "Poções"]}>
        {sessions.slice(0, 12).map((s) => (
          <tr key={s.session.startedAt}>
            <td className={cell}>{dateTime(s.session.startedAt)}</td>
            <td className={cell}><span className="flex items-center gap-3"><ZoneArt id={s.session.placeId} className="size-8 rounded-md" />{zone(names, s.session.placeId)}</span></td>
            <td className={cell}>{duration(s.hours)}</td>
            <td className={cell}>{compact(s.xpPerHour)}</td><td className={cell}>{compact(s.goldPerHour)}</td><td className={cell}>{int(s.killsPerHour)}</td><td className={cell}>{s.session.metrics.potions === undefined ? "—" : int(s.session.metrics.potions)}</td>
          </tr>
        ))}
      </Table>
    </>
  );
}

function Zones({ plan, metric }: { plan: HuntPlan; metric: Metric }) {
  const byGold = metric === "gold";
  const observed = (z: ZoneOption) => (byGold ? z.observed?.goldPerHour : z.observed?.xpPerHour);
  const estimate = (z: ZoneOption) => (byGold ? z.estimatedGold : z.estimatedXp);
  const max = Math.max(1, ...plan.zones.map((z) => Math.max(observed(z) ?? 0, estimate(z)?.[1] ?? 0)));
  const share = (v: number) => `${(v / max) * 100}%`;
  const unit = byGold ? "ouro/h" : "XP/h";
  return (
    <Panel title={`Zonas para o nível ${plan.level}`} className="p-0"
      aside={
        <span className="flex gap-5">
          <span className="flex items-center gap-2"><i className="h-2 w-5 rounded-sm bg-accent" /> Medido</span>
          <span className="flex items-center gap-2"><i className="h-2 w-5 rounded-sm border border-accent bg-accent/20" /> Estimado, do mínimo ao máximo</span>
        </span>
      }>
      <ul>
        {plan.zones.map((z) => {
          const seen = observed(z);
          const range = estimate(z);
          const [fit, tone] = FIT[z.fit];
          const locked = z.fit === "locked";
          return (
            <li key={z.zoneId} className={cn("grid grid-cols-[56px_minmax(130px,1fr)_minmax(180px,1.5fr)_minmax(150px,0.9fr)] items-center gap-5 border-t border-line px-5 py-4 first:border-0", locked && "opacity-60")}>
              <ZoneArt id={z.zoneId} className={cn("size-14 rounded-lg", locked && "grayscale")} />
              <div>
                <span className="font-medium">{z.name}</span><span className="block text-[13px] text-mute">Níveis {z.levels[0]} a {z.levels[1]}</span>
                <span className="mt-1 block">{z.current ? <Badge tone="accent" dot>Caçando aqui</Badge> : <Badge tone={tone}>{locked ? `Abre no nível ${z.opensAt}` : fit}</Badge>}</span>
              </div>
              <div>
                {seen != null ? (
                  <><span className="font-medium">{compact(seen)}</span> <span className="text-[13px] text-mute">{unit}</span>{z.observed && !z.observed.reliable && <span className="text-[13px] text-mute"> em só {duration(z.observed.hours)}</span>}<span className={cn("mt-1.5 block h-2 rounded-sm bg-accent", !z.observed?.reliable && "opacity-40")} style={{ width: share(seen) }} /></>
                ) : range ? (
                  <><span className="text-soft">{compact(range[0])} a {compact(range[1])}</span> <span className="text-[13px] text-mute">{unit}</span><span className="relative mt-1.5 block h-2 rounded-sm bg-accent/20" style={{ width: share(range[1]) }}><span className="absolute inset-y-0 right-0 min-w-1.5 rounded-sm border border-accent bg-accent/30" style={{ left: `${(range[0] / Math.max(1, range[1])) * 100}%` }} /></span></>
                ) : <span className="text-[13px] text-mute">{locked ? "" : "Sem sessão para comparar"}</span>}
              </div>
              <dl className="space-y-0.5 text-[13px] [&_dd]:shrink-0 [&_dd]:text-soft [&_div]:flex [&_div]:justify-between [&_div]:gap-3 [&_dt]:text-mute">
                <div><dt>{byGold ? "Ouro" : "XP"} por abate</dt><dd>{dec(byGold ? z.goldPerKill : z.xpPerKill)}</dd></div>
                {z.relativeDanger !== null && !z.current && <div><dt>Força do monstro</dt><dd>{dec(z.relativeDanger)}×</dd></div>}
                {z.killsPerItem && <div><dt>Abates por item</dt><dd>{int(z.killsPerItem[0])} a {int(z.killsPerItem[1])}</dd></div>}
              </dl>
            </li>
          );
        })}
      </ul>
      <p className="border-t border-line px-5 py-4 text-[13px] text-mute">
        A estimativa parte do seu ritmo medido. O mínimo supõe que você demora mais para vencer monstros mais fortes; o máximo, que o deslocamento domina. O app só recomenda trocar de zona com pelo menos 15 minutos medidos no mesmo nível, com folga de 5. No mapa do jogo, a estrela marca a zona mais alta para o seu nível e a seta verde, o melhor XP por hora do campeão em foco.
      </p>
    </Panel>
  );
}
