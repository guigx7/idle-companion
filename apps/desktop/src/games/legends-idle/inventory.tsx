import type { Comparison, Destination, InventoryView, Names, SortedItem } from "@idle-companion/game-contracts";
import { Package, Search } from "lucide-react";
import { useState } from "react";
import { Card, Empty, Fact, field, Loaded, Note, Screen } from "@/components/common";
import { Badge, type Tone } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Segmented } from "@/components/ui/segmented";
import { Select } from "@/components/ui/select";
import { cn } from "@/lib/cn";
import { change, compact, search } from "@/lib/format";
import { useView } from "@/lib/queries";
import { band, champion, DESTINATIONS, isGear, itemLabel, LOCATIONS, QUALITIES, stat, TIERS } from "./labels";
import { ChampionPicker, ItemTile, ItemTip, Portrait, StatIcon, useChampion } from "./shared";

const NONE = { text: "", quality: "", tier: "", place: "", lock: "" };
/** Most useful first: what needs a decision comes before what is fine as it is. */
const GROUPS: [Destination, string, Tone][] = [
  ["equip", "Melhoram alguém do time agora.", "accent"],
  ["merge", "O trio do Ornn vale a tentativa.", "accent"],
  ["melt", "Rendem a essência que falta para refinar o time.", "accent"],
  ["sell", "Ninguém usa e a essência não faz falta.", "neutral"],
  ["keep", "Há um motivo para não desfazer.", "neutral"],
  ["worn", "Em uso pelos campeões.", "neutral"],
];

/** Same decision, same reason: said once, above the items it covers. */
function byReason(group: Destination, list: SortedItem[]): [string, SortedItem[]][] {
  if (group === "worn") return [["", list]];
  const out = new Map<string, SortedItem[]>();
  for (const s of list) out.set(s.reason, [...(out.get(s.reason) ?? []), s]);
  return [...out];
}

function essences(list: SortedItem[]): string {
  const sums: Record<string, number> = {};
  for (const { essence } of list) if (essence) sums[essence[0]] = (sums[essence[0]] ?? 0) + essence[1];
  return Object.entries(sums).map(([letter, n]) => `${n} ${n === 1 ? "essência" : "essências"} ${letter}`).join(", ");
}

export function Inventory() {
  const query = useView<InventoryView>("inventory");
  const [f, setF] = useState(NONE);
  const [tab, setTab] = useState<Destination | "all">("all");
  const [openId, setOpenId] = useState<string | null>(null);
  const set = (next: Partial<typeof NONE>) => setF({ ...f, ...next });

  return (
    <Loaded query={query}>
      {({ items, names }) => {
        const matches = ({ item }: SortedItem) =>
          (!f.text || search(item.name).includes(search(f.text))) &&
          (!f.quality || item.quality === f.quality) &&
          (!f.tier || item.tier === f.tier) &&
          (!f.place || (item.wornBy ?? item.location) === f.place) &&
          (!f.lock || item.locked === (f.lock === "yes"));
        const shown = items.filter(matches);
        const owners = [...new Set(items.flatMap((s) => s.item.wornBy ?? []))];
        const opened = items.find((s) => s.item.id === openId);
        const groups = GROUPS.map(([id, text, tone]) => ({ id, text, tone, list: shown.filter((s) => s.destination === id) }));
        const visible = groups.filter((g) => g.list.length > 0 && (tab === "all" || tab === g.id));
        return (
          <Screen title="Inventário" lead="Cada item recebe um destino e o motivo. Nada é feito no jogo: quem decide é você.">
            {items.length === 0 ? <Empty title="Mochila ainda não lida" icon={<Package />}>Recarregue a página do jogo com a extensão ativa ou importe um arquivo em Conexão.</Empty> : (
              <>
                <div className="mb-3">
                  <Segmented label="Destino" value={tab} onChange={setTab}
                    options={[["all", "Todos"], ...groups.filter((g) => g.list.length > 0 || g.id === tab).map((g) => [g.id, <>{DESTINATIONS[g.id]} <span className="text-mute">{g.list.length}</span></>] as const)]} />
                </div>
                <div className="mb-8 flex flex-wrap gap-2">
                  <label className={cn(field, "w-64 gap-2")}><Search className="size-4 text-mute" /><input aria-label="Buscar item" placeholder="Buscar item" value={f.text} onChange={(e) => set({ text: e.target.value })} className="w-full bg-transparent outline-none placeholder:text-mute" /></label>
                  <Select label="Qualidade" className="w-36" value={f.quality} onChange={(quality) => set({ quality })} options={[["", "Toda letra"], ...QUALITIES.map((q) => [q, `Letra ${q}`] as const)]} />
                  <Select label="Tipo" className="w-36" value={f.tier} onChange={(tier) => set({ tier })} options={[["", "Todo tipo"], ...Object.entries(TIERS)]} />
                  <Select label="Local" className="w-44" value={f.place} onChange={(place) => set({ place })} options={[["", "Todo lugar"], ["bag", "Mochila"], ["bank", "Baú"], ...owners.map((o) => [o, champion(names, o), <Portrait key={o} id={o} size={21} />] as const)]} />
                  <Select label="Tranca" className="w-44" value={f.lock} onChange={(lock) => set({ lock })} options={[["", "Com ou sem tranca"], ["yes", "Trancados"], ["no", "Destrancados"]]} />
                </div>
                {visible.length === 0 && <Empty title="Nenhum item com esses filtros" action={<Button onClick={() => { setF(NONE); setTab("all"); }}>Limpar filtros</Button>} />}
                <div className="space-y-4">
                  {visible.map((g) => (
                    <Card key={g.id} className="grid gap-x-8 gap-y-4 p-6 md:grid-cols-[200px_minmax(0,1fr)]">
                      <div>
                        <h2 className="flex items-center gap-2">{DESTINATIONS[g.id]} <Badge tone={g.tone}>{g.list.length}</Badge></h2>
                        <p className="mt-1 text-[13px] text-mute">{g.text}</p>
                        {g.id === "melt" && <p className="mt-3 text-[13px] text-soft">{essences(g.list)}</p>}
                        {g.id === "sell" && <p className="mt-3 text-[13px] text-soft">{compact(g.list.reduce((sum, s) => sum + (s.item.sellValue ?? 0), 0))} de ouro</p>}
                      </div>
                      <div className="space-y-5">
                        {byReason(g.id, g.list).map(([reason, list]) => (
                          <div key={reason}>
                            {reason && <p className="mb-2.5 max-w-[72ch] text-[13px] text-soft">{reason}</p>}
                            <ul className="grid grid-cols-[repeat(auto-fill,48px)] gap-4">
                              {list.map((s) => (
                                <li key={s.item.id}>
                                  <ItemTip item={s.item} note={s.destination === "worn" && s.item.wornBy ? `Com ${champion(names, s.item.wornBy)}` : s.reason}>
                                    <button type="button" aria-label={itemLabel(s.item)} onClick={() => setOpenId(s.item.id)} className="block rounded-lg ring-line-strong ring-offset-2 ring-offset-card transition-shadow hover:ring-2"><ItemTile item={s.item} /></button>
                                  </ItemTip>
                                </li>
                              ))}
                            </ul>
                          </div>
                        ))}
                      </div>
                    </Card>
                  ))}
                </div>
              </>
            )}
            <Dialog side open={opened !== undefined} onClose={() => setOpenId(null)} title={opened ? itemLabel(opened.item) : ""}>
              {opened && <Details key={opened.item.id} sorted={opened} items={items} names={names} />}
            </Dialog>
          </Screen>
        );
      }}
    </Loaded>
  );
}

function Details({ sorted, items, names }: { sorted: SortedItem; items: SortedItem[]; names: Names }) {
  const { item, destination, reason } = sorted;
  const place = item.wornBy ? champion(names, item.wornBy) : (LOCATIONS[item.location] ?? item.location);
  return (
    <div className="space-y-6">
      <div className="flex items-center gap-5">
        <ItemTile item={item} size="xl" />
        <div className="space-y-2">
          <div className="flex flex-wrap gap-1.5"><Badge>{TIERS[item.tier] ?? item.tier}</Badge><Badge>{place}</Badge></div>
          <h3 className="text-[20px] leading-7 tracking-[-0.03em]">{DESTINATIONS[destination]}</h3>
        </div>
      </div>
      {destination !== "worn" && <p className="text-soft">{reason}</p>}
      {Object.keys(item.stats).length > 0 && (
        <dl className="divide-y divide-line rounded-lg border border-line">
          {Object.entries(item.stats).map(([k, v]) => {
            const [label, value] = stat(k, v, true);
            return <div key={k} className="flex items-center gap-2.5 px-4 py-2.5"><StatIcon name={k} /><dt className="flex-1 text-soft">{label}</dt><dd className="font-medium">{value}</dd></div>;
          })}
        </dl>
      )}
      <dl className="grid grid-cols-3 gap-3">
        <Fact label="Faixa">{band(item) ?? "—"}</Fact>
        <Fact label="Venda">{item.sellValue === null ? "—" : compact(item.sellValue)}</Fact>
        <Fact label="Tranca">{item.locked ? "Trancado" : "Livre"}</Fact>
      </dl>
      {!item.statsObserved && <Note>Atributos calculados pela wiki.</Note>}
      {isGear(item) && <Compare left={sorted} items={items} names={names} />}
    </div>
  );
}

function Compare({ left, items, names }: { left: SortedItem; items: SortedItem[]; names: Names }) {
  const { id } = useChampion();
  const [other, setOther] = useState("");
  const boots = left.item.tier === "boots";
  const peers = items.filter((s) => s.item.id !== left.item.id && isGear(s.item) && (s.item.tier === "boots") === boots);
  const right = peers.find((s) => s.item.id === other);
  const query = useView<Comparison | null>("compare", { championId: id, left: left.item.id, right: other }, Boolean(id && right));
  if (peers.length === 0) return null;
  const keys = right ? [...new Set([...Object.keys(left.item.stats), ...Object.keys(right.item.stats)])] : [];
  return (
    <section className="space-y-4 border-t border-line pt-6">
      <h3>Trocar por outro</h3>
      <div className="flex gap-2">
        <ChampionPicker />
        <Select label="Comparar com" className="min-w-0 flex-1" value={other} onChange={setOther}
          options={[["", "Escolha um item"], ...peers.map((s) => [s.item.id, `${itemLabel(s.item)}${s.item.wornBy ? `, com ${champion(names, s.item.wornBy)}` : ""}`, <ItemTile key={s.item.id} item={{ ...s.item, count: 1, refine: 0 }} size="sm" className="mr-1" />] as const)]} />
      </div>
      {right && query.data && (
        <>
          <dl className="grid grid-cols-2 gap-3 rounded-lg bg-inset p-4">
            <Fact label="Dano">{change(query.data.damageChange)}</Fact>
            <Fact label="Resistência">{change(query.data.enduranceChange)}</Fact>
          </dl>
          <table className="w-full [&_td]:py-1.5">
            <tbody>
              {keys.map((k) => (
                <tr key={k}><td className="text-soft">{stat(k, 0)[0]}</td><td className="text-right text-mute">{stat(k, left.item.stats[k], true)[1]}</td><td className="w-8 text-center text-mute">→</td><td className="text-right font-medium">{stat(k, right.item.stats[k], true)[1]}</td></tr>
              ))}
            </tbody>
          </table>
          {query.data.warnings.map((w) => <Note key={w} kind="warn">{w}</Note>)}
          <Note>Estimativa para {champion(names, id ?? "")}.{query.data.unevaluated.length > 0 && ` Fora da conta: ${query.data.unevaluated.join("; ")}.`}</Note>
        </>
      )}
    </section>
  );
}
