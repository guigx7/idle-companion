import type { Blocker, BuildView, GearPlan, Item, Simulation, TalentNode, TalentPlan, TargetItem, Tree } from "@idle-companion/game-contracts";
import { RotateCcw, Undo2 } from "lucide-react";
import { useState } from "react";
import { cell, Empty, Fact, Loaded, Note, Panel, Screen, Site, Table } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/select";
import { Tabs } from "@/components/ui/tabs";
import { cn } from "@/lib/cn";
import { change, dec, int } from "@/lib/format";
import { useGoals, useView } from "@/lib/queries";
import { champion, useObjectives, zone } from "./labels";
import { ChampionPicker, ItemName, statLine, useChampion } from "./shared";

const HORIZONS = [["0", "Só os pontos livres"], ["5", "Próximos 5 pontos"], ["10", "Próximos 10 pontos"], ["25", "Próximos 25 pontos"]] as const;

export function Builds() {
  const { id, names } = useChampion();
  const objectives = useObjectives();
  const { goals } = useGoals();
  const [objective, setObjective] = useState("");
  const [horizon, setHorizon] = useState<(typeof HORIZONS)[number][0]>("10");
  const [path, setPath] = useState("");
  const query = useView<BuildView>("build", { championId: id, objective: objective || null, horizon: Number(horizon), path: path === "" ? null : Number(path) }, Boolean(id));
  if (!id) return <Screen title="Builds"><Empty title="Nenhum campeão lido">Abra o jogo com a extensão ativa ou veja a demonstração em Conexão.</Empty></Screen>;
  const goalLabel = objectives.find(([o]) => o === (goals?.actorObjectives[id] ?? goals?.objective ?? "balanced"))?.[1] ?? "Balanceado";
  return (
    <Screen title="Builds" lead="O que está equipado, o melhor que você já tem e o conjunto que o caminho de talentos pede."
      actions={
        <div className="flex gap-3">
          <ChampionPicker />
          <Select label="Objetivo" className="w-56" value={objective} onChange={setObjective} options={[["", `Da conta: ${goalLabel}`], ...objectives]} />
        </div>
      }>
      <Loaded query={query}>
        {(data) => (
          <Tabs tabs={[
            ["gear", "Equipamento", data.gear ? <Gear key="g" plan={data.gear} target={data.target} names={data.names} /> : <Empty key="g" title="Sem cálculo de equipamento">Baixe a base de conhecimento e leia a mochila para comparar.</Empty>],
            ["talents", "Próximos talentos", (
              <div key="t">
                <div className="mb-5 flex gap-3">
                  <Select label="Horizonte" className="w-56" value={horizon} onChange={setHorizon} options={HORIZONS} />
                  <Select label="Caminho" className="w-56" value={path} onChange={setPath} options={[["", "Caminho sugerido"], ...(data.tree?.paths.map((p, i) => [String(i), p.name] as const) ?? [])]} />
                </div>
                {data.talents ? <Talents plan={data.talents} /> : <Empty title="Árvore ainda não lida">O jogo só envia a árvore do campeão em foco. Mude o foco para {champion(names, id)} e recarregue a página do jogo.</Empty>}
              </div>
            )],
            ["simulator", "Simulador", data.tree ? <Simulator key={id} tree={data.tree} championId={id} /> : <Empty key="s" title="Sem a árvore">Baixe a base de conhecimento para simular.</Empty>],
          ]} />
        )}
      </Loaded>
    </Screen>
  );
}

function ItemCell({ item }: { item: Item | undefined }) {
  return item ? <><ItemName item={item} /><span className="block text-[13px] text-soft">{statLine(item)}</span></> : <span className="text-soft">Vazio</span>;
}

function Gear({ plan, target, names }: { plan: GearPlan; target: TargetItem[]; names: BuildView["names"] }) {
  // Pair each slot with what replaces it, keeping the rest in place.
  const removed = new Map(plan.swaps.flatMap((s) => (s.remove ? [[s.remove.id, s.add] as const] : [])));
  const added = plan.swaps.filter((s) => !s.remove).map((s) => s.add);
  const rows: [Item | undefined, Item | undefined][] = [
    ...plan.current.map((i) => [i, removed.get(i.id) ?? i] as [Item, Item]),
    ...added.map((i) => [undefined, i] as [undefined, Item]),
  ];
  const unknown = [...new Set(plan.swaps.flatMap((s) => s.unevaluated))];
  return (
    <div className="space-y-8">
      <div className="flex flex-wrap gap-10">
        <Fact label="Dano com o melhor disponível">{change(plan.damageChange)}</Fact>
        <Fact label="Resistência a dano">{change(plan.enduranceChange)}</Fact>
        <Fact label="Origem">{plan.calibrated ? "Calibrado pelas suas caçadas" : "Estimado pela wiki"}</Fact>
      </div>
      <Table head={["Equipado", "Melhor que você tem", "Ganho"]}>
        {rows.map(([now, best], i) => {
          const swap = plan.swaps.find((s) => s.add.id === best?.id);
          return (
            <tr key={now?.id ?? best?.id ?? i} className={cn(swap && "bg-panel")}>
              <td className={`${cell} pl-3`}><ItemCell item={now} /></td>
              <td className={cell}>{swap ? <ItemCell item={best} /> : <span className="text-soft">Manter</span>}</td>
              <td className={cell}>{swap ? change(swap.gain) : ""}{swap?.takenFrom && <span className="block text-[13px] text-warn">Está com {champion(names, swap.takenFrom)}</span>}</td>
            </tr>
          );
        })}
      </Table>
      {unknown.length > 0 && <Note kind="warn">Efeitos fora da conta: {unknown.join("; ")}.</Note>}
      {plan.derivedStats && <Note kind="warn">Atributos deste campeão calculados pela wiki, sem os talentos. O jogo só envia a ficha do campeão em foco.</Note>}
      <div>
        <h2 className="mb-1">Conjunto alvo</h2>
        <p className="mb-3 text-soft">Itens que a wiki associa ao caminho de talentos.</p>
        {target.length === 0 ? <p className="text-soft">Nenhum conjunto definido para este caminho.</p> : (
          <Table head={["Item", "Você tem", "Começa a cair", "Onde cai"]}>
            {target.map((t) => (
              <tr key={t.id}>
                <td className={cell}><Site url={t.url}>{t.name}</Site>{t.special.length > 0 && <span className="block text-[13px] text-soft">{t.special.join(", ")} (não calculado)</span>}</td>
                <td className={cell}>{t.owned ? <ItemName item={t.owned} /> : "Não"}</td>
                <td className={cell}>Faixa {t.firstBand}</td>
                <td className={cell}>{t.zones.length ? t.zones.map((z) => zone(names, z)).join(", ") : t.firstZone ? `Nenhuma zona aberta. A primeira é ${zone(names, t.firstZone)}` : "Não cai em zonas"}</td>
              </tr>
            ))}
          </Table>
        )}
      </div>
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

function Talents({ plan }: { plan: TalentPlan }) {
  return (
    <div className="space-y-6">
      <div className="flex flex-wrap gap-10">
        <Fact label="Caminho">{plan.path}</Fact><Fact label="Pontos livres">{plan.free}</Fact><Fact label="Gastos">{plan.spent} de {plan.budget}</Fact>
      </div>
      {plan.pathSummary && <p className="max-w-[72ch] text-soft">{plan.pathSummary}</p>}
      {plan.steps.length === 0 ? <Empty title="Nenhum ponto livre">Aumente o horizonte para planejar os próximos níveis.</Empty> : (
        <Table head={["Ordem", "Talento", "Níveis", "Pontos", "Quando", "Ganho"]}>
          {plan.steps.map((s, i) => (
            <tr key={i}>
              <td className={cell}>{i + 1}</td>
              <td className={cell}><span className="font-medium">{s.name}</span>{s.path && s.path !== plan.path && <span className="text-soft"> ({s.path})</span>}<span className="block max-w-[56ch] text-[13px] text-soft">{s.effects.join(" ")}</span></td>
              <td className={cell}>{s.fromRank} a {s.toRank}</td>
              <td className={cell}>{s.cost}</td>
              <td className={cell}>{s.affordableNow ? <span className="text-good">Agora</span> : `Nível ${s.atLevel}`}</td>
              <td className={cell}>{s.gain === null ? <span className="text-soft">Sem cálculo</span> : change(s.gain)}</td>
            </tr>
          ))}
        </Table>
      )}
      <Note>A ordem é uma heurística: usa os efeitos sem condição para calcular e o caminho principal para desempatar.</Note>
      {plan.blocked.length > 0 && (
        <div><h3 className="mb-2">O que ainda está travado</h3><ul className="space-y-1">{plan.blocked.map((b) => <li key={b.nodeId}>{b.name}: <span className="text-soft">{blockerText(b.blocker)}</span></li>)}</ul></div>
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
        if (!sim) return <Empty title="Sem a árvore">Baixe a base de conhecimento para simular.</Empty>;
        const over = sim.spent - sim.budget;
        return (
          <div className="space-y-5">
            <Panel className="sticky top-0 z-10 flex flex-wrap items-center gap-x-10 gap-y-3 border-b border-base">
              <Fact label="Pontos">{sim.spent} de {sim.budget}</Fact>
              <Fact label="Nível necessário">{sim.levelNeeded}</Fact>
              <Fact label="Dano">{sim.damageChange === null ? "Sem cálculo" : change(sim.damageChange)}</Fact>
              <Fact label="Resistência a dano">{sim.enduranceChange === null ? "Sem cálculo" : change(sim.enduranceChange)}</Fact>
              <div className="ml-auto flex gap-2">
                <Button size="sm" disabled={!history.length} onClick={() => setHistory(sim.history.slice(0, -1))}><Undo2 /> Desfazer</Button>
                <Button size="sm" disabled={!history.length} onClick={() => setHistory([])}><RotateCcw /> Recomeçar</Button>
              </div>
            </Panel>
            <Note>Só uma simulação: sua conta não muda.{over > 0 && ` Faltam ${over} pontos para este plano.`}</Note>
            <div className="grid gap-6 xl:grid-cols-4 md:grid-cols-2">
              {columns.map(([name, nodes]) => (
                <div key={name}>
                  <h3 className="mb-2">{name}</h3>
                  <ul className="space-y-1.5">
                    {nodes.map((n) => {
                      const state = sim.nodes.find((s) => s.nodeId === n.id);
                      const rank = state?.rank ?? 0;
                      const legal = state?.nextCost !== null && state !== undefined;
                      return (
                        <li key={n.id}>
                          <button type="button" disabled={!legal} onClick={() => setHistory([...sim.history, n.id])} title={n.effects.join("\n")}
                            className={cn("w-full rounded-md border px-3 py-2 text-left transition-colors", rank > 0 ? "border-brass/60 bg-raised" : "border-line bg-panel", legal ? "hover:border-brass" : "opacity-70")}>
                            <span className="flex justify-between gap-2"><span className="font-medium">{n.name}</span><span className="text-soft">{rank}/{n.costs.length}</span></span>
                            <span className="block text-[13px] text-soft">
                              {KIND[n.kind] && `${KIND[n.kind]}. `}{legal ? `Próximo nível: ${dec(state.nextCost)} ${state.nextCost === 1 ? "ponto" : "pontos"}` : state?.blocker ? blockerText(state.blocker) : ""}
                            </span>
                          </button>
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
