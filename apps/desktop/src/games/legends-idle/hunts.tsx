import type { HuntPlan, HuntView, Names, SessionView, ZoneFit, ZoneOption } from "@idle-companion/game-contracts";
import { useState } from "react";
import { Columns } from "@/components/charts";
import { cell, Empty, Fact, Loaded, Note, NumberField, Panel, Screen, Table } from "@/components/common";
import { Select } from "@/components/ui/select";
import { compact, dateTime, dec, duration, int } from "@/lib/format";
import { useGoals, useView } from "@/lib/queries";
import { champion, zone } from "./labels";
import { ChampionPicker, useChampion } from "./shared";

const FIT: Record<ZoneFit, string> = { locked: "Fechada", dangerous: "Acima do nível", ideal: "Ideal", too_easy: "Fácil demais" };
const METRICS = [["xp", "XP por hora"], ["gold", "Ouro por hora"], ["kills", "Abates por hora"]] as const;
type Metric = (typeof METRICS)[number][0];
const UNIT: Record<Metric, string> = { xp: "XP/h", gold: "ouro/h", kills: "abates/h" };
const rate = (s: SessionView, m: Metric) => ({ xp: s.xpPerHour, gold: s.goldPerHour, kills: s.killsPerHour })[m];

export function Hunts() {
  const query = useView<HuntView>("hunts");
  const { id } = useChampion();
  const { goals, update } = useGoals();
  const [metric, setMetric] = useState<Metric>("xp");
  return (
    <Screen title="Caçadas" lead="Números medidos nas suas sessões, separados do que é estimativa." actions={<ChampionPicker />}>
      <Loaded query={query}>
        {(data) => {
          const plan = data.plans.find((p) => p.championId === id);
          const sessions = data.sessions.filter((s) => s.session.actorId === id);
          return (
            <div className="space-y-10">
              <section>
                <div className="mb-3 flex items-end justify-between gap-4">
                  <h2>Sessões</h2>
                  <Select label="Medida" className="w-44" value={metric} onChange={setMetric} options={METRICS} />
                </div>
                {sessions.length === 0 ? (
                  <Empty title="Nenhuma sessão medida">O jogo só detalha a caçada do campeão em foco. Deixe a aba aberta com {champion(data.names, id ?? "")} em foco para medir.</Empty>
                ) : <Sessions sessions={sessions} metric={metric} names={data.names} />}
              </section>
              {plan ? <Zones plan={plan} metric={metric} /> : <Note>Este campeão está fora do time. Marque-o como prioridade em Configurações para comparar zonas.</Note>}
              <Panel className="max-w-md">
                <h2 className="mb-3">Tempo longe do jogo</h2>
                <NumberField label="Quantas horas a caçada precisa aguentar sozinha" suffix="h" value={goals?.afkHours} onSave={(afkHours) => update({ afkHours })} />
                <p className="mt-2 text-[13px] text-soft">Usado para avisar quando as poções não duram até lá. O jogo conta no máximo 12 h.</p>
              </Panel>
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
  return (
    <div className="grid gap-8 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
      {points.length > 0 && <Columns points={points} unit={UNIT[metric]} title={`${METRICS.find(([m]) => m === metric)![1]}, por sessão`} />}
      <Table head={["Início", "Zona", "Duração", "XP/h", "Ouro/h", "Abates/h", "Poções"]}>
        {sessions.slice(0, 12).map((s) => (
          <tr key={s.session.startedAt}>
            <td className={cell}>{dateTime(s.session.startedAt)}</td><td className={cell}>{zone(names, s.session.placeId)}</td><td className={cell}>{duration(s.hours)}</td>
            <td className={cell}>{compact(s.xpPerHour)}</td><td className={cell}>{compact(s.goldPerHour)}</td><td className={cell}>{int(s.killsPerHour)}</td><td className={cell}>{s.session.metrics.potions === undefined ? "—" : int(s.session.metrics.potions)}</td>
          </tr>
        ))}
      </Table>
    </div>
  );
}

function Zones({ plan, metric }: { plan: HuntPlan; metric: Metric }) {
  const byGold = metric === "gold";
  const observed = (z: ZoneOption) => (byGold ? z.observed?.goldPerHour : z.observed?.xpPerHour);
  const estimate = (z: ZoneOption) => (byGold ? z.estimatedGold : z.estimatedXp);
  const max = Math.max(1, ...plan.zones.map((z) => Math.max(observed(z) ?? 0, estimate(z)?.[1] ?? 0)));
  const share = (v: number) => `${(v / max) * 100}%`;
  return (
    <section>
      <h2>Zonas para o nível {plan.level}</h2>
      <div className="mt-2 mb-3 flex gap-6 text-[13px] text-soft">
        <span className="flex items-center gap-2"><i className="h-2.5 w-5 rounded-sm bg-steel" /> Medido</span>
        <span className="flex items-center gap-2"><i className="h-2.5 w-5 rounded-sm border border-steel bg-steel/20" /> Estimado, do mínimo ao máximo</span>
      </div>
      <Table head={["Zona", "Situação", byGold ? "Ouro por hora" : "XP por hora", byGold ? "Ouro por abate" : "XP por abate", "Força dos monstros", "Abates por item"]}>
        {plan.zones.map((z) => {
          const seen = observed(z);
          const range = estimate(z);
          return (
            <tr key={z.zoneId}>
              <td className={cell}><span className="font-medium">{z.name}</span><span className="block text-[13px] text-soft">Níveis {z.levels[0]} a {z.levels[1]}</span></td>
              <td className={cell}>{z.current ? "Caçando aqui" : z.fit === "locked" ? `Abre no nível ${z.opensAt}` : FIT[z.fit]}</td>
              <td className={`${cell} w-64`}>
                {seen !== undefined ? (
                  <><span className="block h-2.5 rounded-r-sm bg-steel" style={{ width: share(seen) }} /><span className="text-[13px]">{compact(seen)}</span></>
                ) : range ? (
                  <><span className="block h-2.5 rounded-sm border border-steel bg-steel/20" style={{ marginLeft: share(range[0]), width: share(range[1] - range[0]) }} /><span className="text-[13px] text-soft">{compact(range[0])} a {compact(range[1])}</span></>
                ) : <span className="text-[13px] text-soft">{z.fit === "locked" ? "—" : "Sem sessão para comparar"}</span>}
              </td>
              <td className={cell}>{dec(byGold ? z.goldPerKill : z.xpPerKill)}</td>
              <td className={cell}>{z.relativeDanger === null ? "—" : z.current ? "Referência" : `${dec(z.relativeDanger)}×`}</td>
              <td className={cell}>{z.killsPerItem ? `${int(z.killsPerItem[0])} a ${int(z.killsPerItem[1])}` : "—"}</td>
            </tr>
          );
        })}
      </Table>
      <p className="mt-3 max-w-[80ch] text-[13px] text-soft">
        A estimativa parte do seu ritmo medido. O mínimo supõe que você demora mais para vencer monstros mais fortes; o máximo, que o deslocamento domina. Use como triagem e confirme caçando alguns minutos.
      </p>
      {plan.hoursToLevel !== null && <dl className="mt-4"><Fact label="Próximo nível no ritmo atual">{duration(plan.hoursToLevel)}</Fact></dl>}
    </section>
  );
}
