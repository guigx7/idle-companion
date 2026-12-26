import type { ChampionSummary, Item, Names } from "@idle-companion/game-contracts";
import { Select } from "@/components/ui/select";
import { cn } from "@/lib/cn";
import { useUi } from "@/lib/store";
import { champion, itemLabel, stat, useOverview } from "./labels";

export function Quality({ letter }: { letter: string }) {
  const rare = ["A", "S", "SS", "SSS"].includes(letter);
  return (
    <span className={cn("inline-grid h-5 min-w-6 place-items-center rounded px-1 text-[12px] font-semibold", rare ? "bg-brass/20 text-brass" : "bg-line text-ink")}>
      {letter}
    </span>
  );
}

export function ItemName({ item }: { item: Item }) {
  const gear = item.tier !== "junk" && item.tier !== "consumable";
  return (
    <span className="inline-flex items-center gap-2" title={itemLabel(item)}>
      {gear && <Quality letter={item.quality} />}
      <span>{item.name}{item.refine > 0 && ` +${item.refine}`}{item.count > 1 && ` ×${item.count}`}</span>
    </span>
  );
}

export const statLine = (item: Item) =>
  Object.entries(item.stats).map(([k, v]) => stat(k, v, true)).map(([l, v]) => `${v} ${l.toLowerCase()}`).join(", ");

/** The champion being looked at: explicit choice, then the focused one, then the first known. */
export function useChampion(): { id: string | undefined; names: Names | undefined; list: ChampionSummary[]; summary: ChampionSummary | undefined } {
  const chosen = useUi((s) => s.championId);
  const { data } = useOverview();
  const list = data?.champions ?? [];
  const summary = list.find((c) => c.id === chosen) ?? list.find((c) => c.team?.focused) ?? list[0];
  return { id: summary?.id, names: data?.names, list, summary };
}

export function ChampionPicker() {
  const { id, names, list } = useChampion();
  const select = useUi((s) => s.selectChampion);
  if (!id) return null;
  return <Select label="Campeão" className="w-52" value={id} onChange={select} options={list.map((c) => [c.id, `${champion(names, c.id)}, nível ${c.level}`] as const)} />;
}
