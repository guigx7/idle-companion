import type { CraftKind, CraftOption, Names, OrnnView } from "@idle-companion/game-contracts";
import { Hammer } from "lucide-react";
import { useState } from "react";
import { Card, cell, Empty, Fact, Loaded, Note, NumberField, Panel, Screen, Table } from "@/components/common";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import { change, compact, dec, int, pct } from "@/lib/format";
import { useGoals, useView } from "@/lib/queries";
import { champion, itemLabel } from "./labels";
import { ItemLine, ItemTile, ItemTip, Quality } from "./shared";

const KIND: Record<CraftKind, string> = { merge: "Juntar", refine: "Refinar", raise: "Subir de faixa" };
const ESSENCES = ["C", "B", "A", "S", "SS"];
const SHOWN = 10;

export function Ornn() {
  const query = useView<OrnnView>("ornn");
  const { goals, update } = useGoals();
  const [all, setAll] = useState(false);
  return (
    <Loaded query={query}>
      {({ plan, names }) => {
        const steps = plan.options.filter((o) => o.order !== null).sort((a, b) => a.order! - b.order!);
        const others = plan.options.filter((o) => o.order === null);
        return (
          <Screen title="Ornn" lead="Só vale gastar no que vai ficar com você. A sequência cabe no orçamento mesmo se tudo der errado.">
            <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_300px]">
              <div className="space-y-4">
                {plan.holdReason && <Card className="flex items-center gap-4 p-5"><span className="grid size-10 shrink-0 place-items-center rounded-full bg-inset"><Hammer className="size-4.5 text-soft" /></span><p className="text-[15px] leading-6">{plan.holdReason}</p></Card>}
                {steps.map((o) => (
                  <Card key={key(o)} className="p-6">
                    <div className="flex items-center gap-4">
                      <span className="flex -space-x-3">{o.items.map((i) => <ItemTile key={i.id} item={i} className="ring-3 ring-card" />)}</span>
                      <div className="min-w-0 flex-1">
                        <h2>{o.order}. {KIND[o.kind]} {o.items[0]!.name}</h2>
                        <p className="text-[13px] text-mute">De {o.from} para {o.to}{o.championId && `, em ${champion(names, o.championId)}`}</p>
                      </div>
                      {o.gain !== null && <Badge tone="good">{change(o.gain)}</Badge>}
                    </div>
                    <dl className="mt-5 grid grid-cols-2 gap-4 md:grid-cols-4">
                      <Fact label="Chance por tentativa">{pct(o.chance)}</Fact>
                      {o.overallChance !== o.chance && <Fact label={`Usando as ${o.items.length} cópias`}>{pct(o.overallChance)}</Fact>}
                      <Fact label="Ouro em média" title={int(o.expectedGold)}>{compact(o.expectedGold)}</Fact>
                      <Fact label="Ouro no pior caso">{o.worstGold === null ? "Sem limite" : compact(o.worstGold)}</Fact>
                      <Fact label="Sobra no pior caso">{compact(o.goldAfter)}</Fact>
                      {o.essence && <Fact label={`Essências ${o.essence.quality}`}>{dec(o.essence.expected)}, até {o.essence.worst ?? "sem limite"}</Fact>}
                    </dl>
                    {o.risks.length > 0 && <div className="mt-4 space-y-1">{o.risks.map((r) => <Note key={r} kind="warn">{r}</Note>)}</div>}
                  </Card>
                ))}
                {plan.passing.length > 0 && (
                  <Panel title="Não gaste nestes" aside="Vão ser trocados">
                    <ul className="flex flex-wrap gap-4">
                      {plan.passing.map(({ item, championId, reason }) => (
                        <li key={item.id}><ItemTip item={item} note={`${champion(names, championId)}. ${reason}`}><button type="button" aria-label={`${itemLabel(item)}, de ${champion(names, championId)}. ${reason}`} className="block rounded-lg"><ItemTile item={item} /></button></ItemTip></li>
                      ))}
                    </ul>
                  </Panel>
                )}
                {others.length > 0 && <Options options={all ? others : others.slice(0, SHOWN)} names={names} />}
                {others.length > SHOWN && !all && <Button onClick={() => setAll(true)}>Mostrar todas ({others.length})</Button>}
                {steps.length + others.length === 0 && <Empty title="Nada a avaliar no Ornn" icon={<Hammer />} />}
              </div>
              <aside className="space-y-4">
                <Panel title="Orçamento">
                  <dl className="mb-5 grid grid-cols-2 gap-3">
                    <Fact label="Ouro" title={int(plan.gold)}>{compact(plan.gold)}</Fact>
                    <Fact label="Pode gastar" title={int(plan.spendable)}>{compact(plan.spendable)}</Fact>
                  </dl>
                  <NumberField label="Reserva que nunca deve ser gasta" suffix="ouro" value={goals?.reserves.gold} onSave={(n) => update({ reserves: { ...goals?.reserves, gold: n ?? 0 } })} />
                </Panel>
                <Panel title="Essências" aside={plan.essence ? undefined : <Badge tone="warn">Falta ler</Badge>}>
                  {plan.essence ? (
                    <ul className="flex justify-between">
                      {ESSENCES.map((l) => <li key={l} className="text-center"><Quality letter={l} /><span className="mt-1 block text-[16px] font-semibold">{int(plan.essence![l] ?? 0)}</span>{plan.goals[l] && <span className="block text-[13px] text-mute" title="Para refinar os itens que vão ficar">meta {int(plan.goals[l].needed)}</span>}</li>)}
                    </ul>
                  ) : <p className="text-soft">Abra a mochila no jogo (tecla I). O app lê tudo sozinho.</p>}
                </Panel>
              </aside>
            </div>
          </Screen>
        );
      }}
    </Loaded>
  );
}

const key = (o: CraftOption) => `${o.kind}:${o.items.map((i) => i.id).join()}:${o.to}`;

function Options({ options, names }: { options: CraftOption[]; names: Names }) {
  return (
    <Table head={["Outras opções", "Chance", "Ouro médio", "Ganho", "Por que não agora"]}>
      {options.map((o) => (
        <tr key={key(o)}>
          <td className={cell}><ItemLine item={o.items[0]!} detail={`${KIND[o.kind]}, de ${o.from} para ${o.to}${o.championId ? `, em ${champion(names, o.championId)}` : ""}`} /></td>
          <td className={cell}>{pct(o.chance)}</td>
          <td className={cell}>{compact(o.expectedGold)}</td>
          <td className={cell}>{o.gain === null ? "—" : change(o.gain)}</td>
          <td className={cn(cell, "max-w-64 text-[13px] text-soft")}>{[...o.blockers, ...o.risks].join(" ") || "Cabe sozinha, mas não depois dos passos anteriores."}</td>
        </tr>
      ))}
    </Table>
  );
}
