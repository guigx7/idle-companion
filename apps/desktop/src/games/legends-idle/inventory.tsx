import type { Comparison, InventoryView, SortedItem } from "@idle-companion/game-contracts";
import { Lock } from "lucide-react";
import { useState } from "react";
import { cell, Empty, Loaded, Note, Screen, Table } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Select } from "@/components/ui/select";
import { change, compact, search } from "@/lib/format";
import { useView } from "@/lib/queries";
import { band, champion, DESTINATIONS, LOCATIONS, QUALITIES, stat, TIERS } from "./labels";
import { ChampionPicker, ItemName, statLine, useChampion } from "./shared";

const PAGE = 60;
const NONE = { text: "", quality: "", tier: "", location: "", owner: "", destination: "", lock: "" };

export function Inventory() {
  const query = useView<InventoryView>("inventory");
  const [f, setF] = useState(NONE);
  const [picked, setPicked] = useState<string[]>([]);
  const [comparing, setComparing] = useState(false);
  const [limit, setLimit] = useState(PAGE);
  const set = (change: Partial<typeof NONE>) => { setF({ ...f, ...change }); setLimit(PAGE); };
  const toggle = (id: string) => setPicked((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id].slice(-2)));

  return (
    <Loaded query={query}>
      {({ items, names }) => {
        const matches = (s: SortedItem) =>
          (!f.text || search(s.item.name).includes(search(f.text))) &&
          (!f.quality || s.item.quality === f.quality) &&
          (!f.tier || s.item.tier === f.tier) &&
          (!f.location || s.item.location === f.location) &&
          (!f.owner || (f.owner === "none" ? !s.item.wornBy : s.item.wornBy === f.owner)) &&
          (!f.destination || s.destination === f.destination) &&
          (!f.lock || s.item.locked === (f.lock === "yes"));
        const shown = items.filter(matches);
        const owners = [...new Set(items.flatMap((s) => s.item.wornBy ?? []))];
        const pair = picked.flatMap((id) => items.find((s) => s.item.id === id) ?? []);
        return (
          <Screen title="Inventário" lead="Cada item recebe um destino e o motivo. Nada é feito no jogo: quem decide é você."
            actions={<Button disabled={pair.length !== 2} onClick={() => setComparing(true)}>{pair.length === 2 ? "Comparar os 2 marcados" : "Marque 2 itens para comparar"}</Button>}>
            {items.length === 0 ? <Empty title="Mochila ainda não lida">Recarregue a página do jogo com a extensão ativa ou importe um arquivo em Conexão.</Empty> : (
              <>
                <div className="mb-4 grid grid-cols-[repeat(auto-fit,minmax(130px,1fr))] gap-2">
                  <input aria-label="Buscar item" placeholder="Buscar item" value={f.text} onChange={(e) => set({ text: e.target.value })} className="h-9 rounded-md border border-line bg-panel px-3 placeholder:text-soft" />
                  <Select label="Destino" value={f.destination} onChange={(destination) => set({ destination })} options={[["", "Todo destino"], ...Object.entries(DESTINATIONS)]} />
                  <Select label="Qualidade" value={f.quality} onChange={(quality) => set({ quality })} options={[["", "Toda letra"], ...QUALITIES.map((q) => [q, `Letra ${q}`] as const)]} />
                  <Select label="Tipo" value={f.tier} onChange={(tier) => set({ tier })} options={[["", "Todo tipo"], ...Object.entries(TIERS)]} />
                  <Select label="Local" value={f.location} onChange={(location) => set({ location })} options={[["", "Todo local"], ...Object.entries(LOCATIONS)]} />
                  <Select label="Dono" value={f.owner} onChange={(owner) => set({ owner })} options={[["", "Todo dono"], ["none", "Sem dono"], ...owners.map((o) => [o, champion(names, o)] as const)]} />
                  <Select label="Tranca" value={f.lock} onChange={(lock) => set({ lock })} options={[["", "Com ou sem tranca"], ["yes", "Trancados"], ["no", "Destrancados"]]} />
                </div>
                {shown.length === 0 ? <Empty title="Nenhum item com esses filtros" action={<Button onClick={() => set(NONE)}>Limpar filtros</Button>} /> : (
                  <Table head={["", "Item", "Atributos", "Faixa", "Onde", "Destino", "Venda"]}>
                    {shown.slice(0, limit).map((s) => (
                      <tr key={s.item.id}>
                        <td className={cell}>
                          {["junk", "consumable"].includes(s.item.tier) ? null : (
                            <input type="checkbox" aria-label={`Comparar ${s.item.name} ${s.item.quality}`} checked={picked.includes(s.item.id)} onChange={() => toggle(s.item.id)} className="size-4 accent-brass" />
                          )}
                        </td>
                        <td className={cell}><span className="inline-flex items-center gap-1.5"><ItemName item={s.item} />{s.item.locked && <Lock className="size-3.5 text-soft" aria-label="trancado" />}</span></td>
                        <td className={`${cell} max-w-72 text-[13px] text-soft`}>{statLine(s.item) || "—"}</td>
                        <td className={cell}>{band(s.item) ?? "—"}</td>
                        <td className={cell}>{s.item.wornBy ? champion(names, s.item.wornBy) : (LOCATIONS[s.item.location] ?? s.item.location)}</td>
                        <td className={cell}><span className="font-medium">{DESTINATIONS[s.destination]}</span>{s.destination !== "worn" && <span className="block text-[13px] text-soft">{s.reason}</span>}</td>
                        <td className={cell}>{s.item.sellValue === null ? "—" : compact(s.item.sellValue)}</td>
                      </tr>
                    ))}
                  </Table>
                )}
                {shown.length > limit && <Button className="mt-4" onClick={() => setLimit(limit + PAGE)}>Mostrar mais ({shown.length - limit})</Button>}
              </>
            )}
            <Dialog open={comparing && pair.length === 2} onClose={() => setComparing(false)} title="Comparar itens">
              {pair.length === 2 && <Compare left={pair[0]!} right={pair[1]!} />}
            </Dialog>
          </Screen>
        );
      }}
    </Loaded>
  );
}

function Compare({ left, right }: { left: SortedItem; right: SortedItem }) {
  const { id, names } = useChampion();
  const query = useView<Comparison | null>("compare", { championId: id, left: left.item.id, right: right.item.id }, Boolean(id));
  const keys = [...new Set([...Object.keys(left.item.stats), ...Object.keys(right.item.stats)])];
  return (
    <div className="space-y-5">
      <Table head={["", <ItemName key="l" item={left.item} />, <ItemName key="r" item={right.item} />]}>
        {keys.map((k) => (
          <tr key={k}>
            <td className={`${cell} text-soft`}>{stat(k, 0)[0]}</td>
            <td className={cell}>{stat(k, left.item.stats[k], true)[1]}</td>
            <td className={cell}>{stat(k, right.item.stats[k], true)[1]}</td>
          </tr>
        ))}
        <tr><td className={`${cell} text-soft`}>Faixa</td><td className={cell}>{band(left.item) ?? "—"}</td><td className={cell}>{band(right.item) ?? "—"}</td></tr>
        <tr><td className={`${cell} text-soft`}>Destino</td><td className={cell}>{DESTINATIONS[left.destination]}</td><td className={cell}>{DESTINATIONS[right.destination]}</td></tr>
      </Table>
      <ChampionPicker />
      {query.data && (
        <div className="space-y-2">
          <p>
            Trocar o primeiro pelo segundo em {champion(names, id ?? "")}: dano {change(query.data.damageChange)}, resistência {change(query.data.enduranceChange)} <span className="text-soft">(estimado)</span>
          </p>
          {query.data.warnings.map((w) => <Note key={w} kind="warn">{w}</Note>)}
          {query.data.unevaluated.length > 0 && <Note>Fora da conta: {query.data.unevaluated.join("; ")}.</Note>}
        </div>
      )}
    </div>
  );
}
