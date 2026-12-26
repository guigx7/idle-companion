import type { Blocker, BuildView, GearPlan, Item, Simulation, TalentNode, TalentPlan, TargetItem, Tree } from "@idle-companion/game-contracts";
import { ArrowRight, Check, Lock, RotateCcw, Shield, Undo2 } from "lucide-react";
import { useState } from "react";
import { Card, Empty, Fact, Loaded, Meter, Note, Panel, Screen, Site, Stats } from "@/components/common";
import { Picture } from "@/components/picture";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/select";
import { Tabs } from "@/components/ui/tabs";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import { change, dec, int } from "@/lib/format";
import { useGoals, useView } from "@/lib/queries";
import { champion, useObjectives, zone } from "./labels";
import { ChampionPicker, ItemLine, ItemTile, useChampion } from "./shared";

const HORIZONS = [["0", "Só os pontos livres"], ["5", "Próximos 5 pontos"], ["10", "Próximos 10 pontos"], ["25", "Próximos 25 pontos"]] as const;

export function Builds() {
  const { id } = useChampion();
  const objectives = useObjectives();
  const { goals } = useGoals();
  const [objective, setObjective] = useState("");
  const [horizon, setHorizon] = useState<(typeof HORIZONS)[number][0]>("10");
  const [path, setPath] = useState("");
  const query = useView<BuildView>("build", { championId: id, objective: objective || null, horizon: Number(horizon), path: path === "" ? null : Number(path) }, Boolean(id));
  if (!id) return <Screen title="Builds"><Empty title="Nenhum campeão lido" icon={<Shield />}>Abra o jogo com a extensão ativa ou veja a demonstração em Conexão.</Empty></Screen>;
  const goalLabel = objectives.find(([o]) => o === (goals?.actorObjectives[id] ?? goals?.objective ?? "balanced"))?.[1] ?? "Balanceado";
  return (
    <Screen title="Builds" lead="O que está equipado, o melhor que você já tem e o conjunto que o caminho de talentos pede."
      actions={<><ChampionPicker /><Select label="Objetivo" className="w-56" value={objective} onChange={setObjective} options={[["", `Da conta: ${goalLabel}`], ...objectives]} /></>}>
      <Loaded query={query}>
        {(data) => (
          <Tabs tabs={[
            ["gear", "Equipamento", data.gear ? <Gear key="g" plan={data.gear} target={data.target} names={data.names} /> : <Empty key="g" title="Sem cálculo de equipamento">Baixe a base de conhecimento e leia a mochila para comparar.</Empty>],
            ["talents", "Próximos talentos", (
              <div key="t">
                <div className="mb-6 flex gap-2">
                  <Select label="Horizonte" className="w-56" value={horizon} onChange={setHorizon} options={HORIZONS} />
                  <Select label="Caminho" className="w-56" value={path} onChange={setPath} options={[["", "Caminho sugerido"], ...(data.tree?.paths.map((p, i) => [String(i), p.name] as const) ?? [])]} />
                </div>
                {data.talents ? <Talents plan={data.talents} tree={data.tree} /> : <Empty title="Árvore ainda não lida">Abra a mochila no jogo (tecla I): os talentos de todo o time vêm junto.</Empty>}
              </div>
            )],
            ["simulator", "Simulador", data.tree ? <Simulator key={id} tree={data.tree} championId={id} /> : <Empty key="s" title="Sem a árvore">Baixe a base de conhecimento para simular.</Empty>],
          ]} />
        )}
      </Loaded>
    </Screen>
  );
}

function Gear({ plan, target, names }: { plan: GearPlan; target: TargetItem[]; names: BuildView["names"] }) {
  const removed = new Set(plan.swaps.flatMap((s) => (s.remove ? [s.remove.id] : [])));
  const kept = plan.current.filter((i) => !removed.has(i.id));
  const unknown = [...new Set(plan.swaps.flatMap((s) => s.unevaluated))];
  return (
    <div className="space-y-6">
      <Stats items={[
        { label: "Dano com o melhor disponível", value: change(plan.damageChange) },
        { label: "Resistência a dano", value: change(plan.enduranceChange) },
        { label: "Trocas sugeridas", value: plan.swaps.length, hint: plan.calibrated ? "Calibrado pelas suas caçadas" : "Estimado pela wiki" },
      ]} />
      {plan.swaps.length > 0 && (
        <Panel title="Troque agora" className="p-0">
          <ul>
            {plan.swaps.map((s) => (
              <li key={s.add.id} className="grid grid-cols-[minmax(0,1fr)_24px_minmax(0,1fr)_72px] items-center gap-5 border-t border-line px-5 py-4 first:border-0">
                {s.remove ? <span className="opacity-65"><ItemLine item={s.remove} /></span> : <span className="flex items-center gap-3.5 text-mute"><ItemTile item={undefined} /> Espaço livre</span>}
                <ArrowRight aria-label="por" className="size-4 text-mute" />
                <span><ItemLine item={s.add} />{s.takenFrom && <span className="mt-1.5 block text-[13px] text-warn">Está com {champion(names, s.takenFrom)}</span>}</span>
                <Badge tone="good" className="justify-self-end">{change(s.gain)}</Badge>
              </li>
            ))}
          </ul>
        </Panel>
      )}
      {unknown.length > 0 && <Note kind="warn">Efeitos fora da conta: {unknown.join("; ")}.</Note>}
      {plan.derivedStats && <Note>Atributos deste campeão calculados pela wiki, sem os talentos. A ficha exata é lida quando ele estiver em foco no jogo.</Note>}
      <Panel title={plan.swaps.length > 0 ? "Mantenha" : "Você já usa o melhor que tem"}>
        {kept.length === 0 ? <p className="text-mute">Nenhum item lido.</p> : <ul className="grid gap-5 md:grid-cols-2 xl:grid-cols-3">{kept.map((i: Item) => <li key={i.id}><ItemLine item={i} /></li>)}</ul>}
      </Panel>
      <Panel title="Conjunto alvo" aside="Itens que a wiki associa ao caminho de talentos" className="p-0">
        {target.length === 0 ? <p className="p-5 text-mute">Nenhum conjunto definido para este caminho.</p> : (
          <ul>
            {target.map((t) => (
              <li key={t.id} className="flex items-center gap-4 border-t border-line px-5 py-4 first:border-0">
                <span className={cn("grid size-12 shrink-0 place-items-center overflow-hidden rounded-lg bg-inset", !t.owned && "opacity-55 grayscale")}><Picture src={`item/${t.id}`} size={48} /></span>
                <div className="min-w-0 flex-1">
                  <Site url={t.url}>{t.name}</Site>
                  <p className="text-[13px] text-mute">
                    {t.zones.length ? `Cai em ${t.zones.map((z) => zone(names, z)).join(", ")}` : t.firstZone ? `Começa a cair em ${zone(names, t.firstZone)}` : "Não cai em zonas"}, a partir da faixa {t.firstBand}
                    {t.special.length > 0 && `. Efeito não calculado: ${t.special.join(", ")}`}
                  </p>
                </div>
                {t.owned ? <Badge tone="good"><Check className="size-3.5" /> Você tem, letra {t.owned.quality}</Badge> : <Badge>Falta</Badge>}
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </div>
  );
}

function blockerText(b: Blocker): string {
  switch (b.type) {
    case "maxRank": return "Completo";
    case "gate": return `Precisa de ${b.need} pontos nas fileiras de baixo (tem ${b.have})`;
    case "exclusive": return `Excluído por ${b.chosen}`;
    case "feat": return `${b.text}: ${b.progress === null ? "contagem não lida" : `${int(b.progress)} de ${int(b.target)}`}`;
  }
}

function SkillIcon({ championId, node, size = 42, className }: { championId: string; node: TalentNode | undefined; size?: number; className?: string }) {
  const slot = node && node.skill.length === 1 ? node.skill.toLowerCase() : "p";
  return <span className={cn("grid shrink-0 overflow-hidden rounded-lg bg-inset", className)} style={{ width: size, height: size }}><Picture src={`skill/${championId}-${slot}`} size={size} /></span>;
}

function Talents({ plan, tree }: { plan: TalentPlan; tree: Tree | null }) {
  const node = (id: string) => tree?.nodes.find((n) => n.id === id);
  return (
    <div className="space-y-6">
      <Stats items={[{ label: "Caminho", value: plan.path }, { label: "Pontos livres", value: plan.free }, { label: "Gastos", value: <>{plan.spent}<span className="text-mute"> / {plan.budget}</span></> }]} />
      {plan.pathSummary && <p className="max-w-[72ch] text-[15px] leading-6 text-soft">{plan.pathSummary}</p>}
      {plan.steps.length === 0 ? <Empty title="Nenhum ponto livre">Aumente o horizonte para planejar os próximos níveis.</Empty> : (
        <Card className="overflow-hidden">
          <ol>
            {plan.steps.map((s, i) => (
              <li key={i} className="flex items-center gap-4 border-t border-line px-5 py-4 first:border-0">
                <span className="w-5 shrink-0 text-right font-mono text-[12px] text-mute">{i + 1}</span>
                <SkillIcon championId={plan.championId} node={node(s.nodeId)} />
                <div className="min-w-0 flex-1">
                  <p><span className="font-medium">{s.name}</span> <span className="text-mute">nível {s.fromRank} → {s.toRank}{s.path && s.path !== plan.path && `, em ${s.path}`}</span></p>
                  <p className="text-[13px] text-soft"><span className="text-mute">Completo:</span> {s.effects.join(" ")}</p>
                </div>
                {s.gain !== null && <span className="shrink-0 font-medium text-good">{change(s.gain)}</span>}
                <span className="w-20 shrink-0 text-right text-[13px] text-mute">{s.cost} {s.cost === 1 ? "ponto" : "pontos"}</span>
                <span className="w-20 shrink-0 text-right">{s.affordableNow ? <Badge tone="good">Agora</Badge> : <Badge>Nível {s.atLevel}</Badge>}</span>
              </li>
            ))}
          </ol>
        </Card>
      )}
      <Note>A ordem é uma heurística: usa os efeitos sem condição para calcular e o caminho principal para desempatar.</Note>
      {plan.blocked.length > 0 && (
        <Panel title="O que ainda está travado" className="p-0">
          <ul>
            {plan.blocked.map((b) => (
              <li key={b.nodeId} className="flex items-center gap-4 border-t border-line px-5 py-3 first:border-0">
                <SkillIcon championId={plan.championId} node={node(b.nodeId)} className="opacity-50 grayscale" />
                <div className="flex-1"><span className="font-medium">{b.name}</span><span className="block text-[13px] text-mute">{blockerText(b.blocker)}</span></div>
                {b.blocker.type === "feat" && b.blocker.progress !== null && <Meter className="w-32" label={`Façanha de ${b.name}`} value={b.blocker.progress} max={b.blocker.target} />}
              </li>
            ))}
          </ul>
        </Panel>
      )}
    </div>
  );
}

const KIND = { talent: "", technique: "Técnica", stance: "Postura", apex: "Ápice" } as const;

function Simulator({ tree, championId }: { tree: Tree; championId: string }) {
  const [history, setHistory] = useState<string[]>([]);
  const query = useView<Simulation | null>("simulate", { championId, history });
  const columns: [string, TalentNode[]][] = [
    ["Raiz", tree.nodes.filter((n) => n.path === null)],
    ...tree.paths.map((p, i) => [p.name, tree.nodes.filter((n) => n.path === i).sort((a, b) => a.row - b.row)] as [string, TalentNode[]]),
  ];
  return (
    <Loaded query={query}>
      {(sim) => {
        const over = sim.spent - sim.budget;
        return (
          <div className="space-y-6">
            <Card className="sticky top-4 z-10 flex flex-wrap items-center gap-x-10 gap-y-3 px-5 py-4 shadow-float">
              <Fact label="Pontos">{sim.spent} de {sim.budget}</Fact>
              <Fact label="Nível necessário">{sim.levelNeeded}</Fact>
              <Fact label="Dano">{sim.damageChange === null ? "Sem cálculo" : change(sim.damageChange)}</Fact>
              <Fact label="Resistência a dano">{sim.enduranceChange === null ? "Sem cálculo" : change(sim.enduranceChange)}</Fact>
              <div className="ml-auto flex gap-2">
                <Button size="sm" disabled={!history.length} onClick={() => setHistory(sim.history.slice(0, -1))}><Undo2 /> Desfazer</Button>
                <Button size="sm" disabled={!history.length} onClick={() => setHistory([])}><RotateCcw /> Recomeçar</Button>
              </div>
            </Card>
            <Note>Só uma simulação: sua conta não muda.{over > 0 && ` Faltam ${over} pontos para este plano.`}</Note>
            <div className="grid gap-5 md:grid-cols-2 xl:grid-cols-4">
              {columns.map(([name, nodes]) => (
                <div key={name}>
                  <h2 className="mb-3">{name}</h2>
                  <ul className="space-y-2">
                    {nodes.map((n) => {
                      const state = sim.nodes.find((s) => s.nodeId === n.id);
                      const rank = state?.rank ?? 0;
                      const legal = state !== undefined && state.nextCost !== null;
                      const done = state?.blocker?.type === "maxRank";
                      const note = legal ? `Próximo nível: ${dec(state.nextCost)} ${state.nextCost === 1 ? "ponto" : "pontos"}` : state?.blocker ? blockerText(state.blocker) : "";
                      return (
                        <li key={n.id}>
                          <Tooltip content={<>{n.effects.map((e) => <span key={e} className="block">{e}</span>)}</>}>
                            <button type="button" aria-disabled={!legal} disabled={!legal} onClick={() => setHistory([...sim.history, n.id])}
                              className={cn("flex w-full items-center gap-3 rounded-xl border bg-card p-2.5 text-left shadow-card transition-colors", rank > 0 ? "border-line-strong" : "border-line", legal && "hover:border-ink")}>
                              <SkillIcon championId={championId} node={n} className={cn(rank === 0 && !legal && "opacity-45 grayscale")} />
                              <span className="min-w-0 flex-1">
                                <span className="flex items-baseline justify-between gap-2"><span className="truncate font-medium">{n.name}</span><span className={cn("font-mono text-[12px]", done ? "text-good" : "text-mute")}>{rank}/{n.costs.length}</span></span>
                                <span className="block text-[12px] leading-4 text-mute">{!legal && !done && <Lock aria-hidden className="mr-1 inline size-3 align-[-1px]" />}{KIND[n.kind] && `${KIND[n.kind]}. `}{note}</span>
                              </span>
                            </button>
                          </Tooltip>
                        </li>
                      );
                    })}
                  </ul>
                </div>
              ))}
            </div>
          </div>
        );
      }}
    </Loaded>
  );
}
