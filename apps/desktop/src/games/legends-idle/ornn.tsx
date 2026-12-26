import type { CraftKind, CraftOption, Names, OrnnView } from "@idle-companion/game-contracts";
import { useState } from "react";
import { cell, Empty, Fact, Loaded, Note, NumberField, Panel, Screen, Table } from "@/components/common";
import { Button } from "@/components/ui/button";
import { change, compact, dec, int, pct } from "@/lib/format";
import { useGoals, useProfile, useRequest, useView } from "@/lib/queries";
import { champion } from "./labels";
import { ItemName } from "./shared";

const KIND: Record<CraftKind, string> = { merge: "Juntar", refine: "Refinar", raise: "Subir de faixa" };
const ESSENCES = ["C", "B", "A", "S", "SS"];
const SHOWN = 12;

export function Ornn() {
  const query = useView<OrnnView>("ornn");
  const profile = useProfile();
  const { goals, update } = useGoals();
  const save = useRequest<"saveManual">("Essências salvas.");
  const [all, setAll] = useState(false);
  return (
    <Loaded query={query}>
      {({ plan, names }) => {
        const steps = plan.options.filter((o) => o.order !== null).sort((a, b) => a.order! - b.order!);
        const others = plan.options.filter((o) => o.order === null);
        const essence = plan.essence ?? {};
        const setEssence = (letter: string, n: number | null) => {
          if (!profile) return;
          const next = { ...essence, [letter]: Math.round(n ?? 0) };
          save.mutate({ command: "saveManual", profileId: profile.id, section: "materials", data: { essence: next } });
        };
        return (
          <Screen title="Ornn" lead="Só entra na sequência o que cabe no orçamento mesmo se tudo der errado.">
            <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_300px]">
              <div>
                <h2 className="mb-3">Faça nesta ordem</h2>
                {plan.holdReason && <Panel className="mb-4"><p>{plan.holdReason}</p></Panel>}
                {steps.length > 0 && (
                  <ol className="space-y-3">
                    {steps.map((o) => (
                      <li key={key(o)}>
                        <Panel>
                          <div className="flex flex-wrap items-baseline justify-between gap-2">
                            <h3>{o.order}. {KIND[o.kind]} {o.items[0]!.name}, de {o.from} para {o.to}</h3>
                            {o.championId && <span className="text-soft">{champion(names, o.championId)}</span>}
                          </div>
                          <dl className="mt-3 grid grid-cols-2 gap-3 md:grid-cols-4">
                            <Fact label="Chance por tentativa">{pct(o.chance)}</Fact>
                            <Fact label="Ouro em média" title={int(o.expectedGold)}>{compact(o.expectedGold)}</Fact>
                            <Fact label="Ouro no pior caso">{o.worstGold === null ? "Sem limite" : compact(o.worstGold)}</Fact>
                            <Fact label="Sobra no pior caso">{compact(o.goldAfter)}</Fact>
                            {o.gain !== null && <Fact label="Ganho estimado">{change(o.gain)}</Fact>}
                            {o.essence && <Fact label={`Essências ${o.essence.quality}`}>{dec(o.essence.expected)} em média, até {o.essence.worst ?? "sem limite"}</Fact>}
                          </dl>
                          {o.risks.length > 0 && <div className="mt-3 space-y-1">{o.risks.map((r) => <Note key={r} kind="warn">{r}</Note>)}</div>}
                        </Panel>
                      </li>
                    ))}
                  </ol>
                )}
                <h2 className="mt-8 mb-3">Outras opções</h2>
                {others.length === 0 ? <Empty title="Nada mais a avaliar" /> : (
                  <>
                    <Options options={all ? others : others.slice(0, SHOWN)} names={names} />
                    {others.length > SHOWN && !all && <Button className="mt-3" onClick={() => setAll(true)}>Mostrar todas ({others.length})</Button>}
                  </>
                )}
              </div>
              <aside className="space-y-6">
                <Panel>
                  <h2 className="mb-3">Orçamento</h2>
                  <dl className="mb-4 grid grid-cols-2 gap-3">
                    <Fact label="Ouro" title={int(plan.gold)}>{compact(plan.gold)}</Fact>
                    <Fact label="Pode gastar" title={int(plan.spendable)}>{compact(plan.spendable)}</Fact>
                  </dl>
                  <NumberField label="Reserva que nunca deve ser gasta" suffix="ouro" value={goals?.reserves.gold} onSave={(n) => update({ reserves: { ...goals?.reserves, gold: n ?? 0 } })} />
                </Panel>
                <Panel>
                  <h2 className="mb-1">Essências</h2>
                  <p className="mb-3 text-[13px] text-soft">O jogo não envia esses números à página. Copie da aba Materiais da mochila.</p>
                  <div className="grid grid-cols-2 gap-3">
                    {ESSENCES.map((l) => <NumberField key={l} label={`Letra ${l}`} value={plan.essence ? (essence[l] ?? 0) : null} onSave={(n) => setEssence(l, n)} />)}
                  </div>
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
    <Table head={["Operação", "Item", "Chance", "Ouro médio", "Pior caso", "Ganho", "Por que não agora"]}>
      {options.map((o) => (
        <tr key={key(o)}>
          <td className={cell}>{KIND[o.kind]}<span className="block text-[13px] text-soft">{o.from} para {o.to}</span></td>
          <td className={cell}><ItemName item={o.items[0]!} />{o.championId && <span className="block text-[13px] text-soft">{champion(names, o.championId)}</span>}</td>
          <td className={cell}>{pct(o.chance)}</td>
          <td className={cell}>{compact(o.expectedGold)}</td>
          <td className={cell}>{o.worstGold === null ? "Sem limite" : compact(o.worstGold)}</td>
          <td className={cell}>{o.gain === null ? "—" : change(o.gain)}</td>
          <td className={`${cell} max-w-72 text-[13px] text-soft`}>{[...o.blockers, ...o.risks].join(" ") || "Cabe sozinha, mas não depois dos passos anteriores."}</td>
        </tr>
      ))}
    </Table>
  );
}
