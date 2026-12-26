import type { ChampionSummary, InventoryView, Item, Names, Recommendation, Step } from "@idle-companion/game-contracts";
import { ArrowRight, Hammer, Lock, Target } from "lucide-react";
import type { ReactNode } from "react";
import { Picture } from "@/components/picture";
import type { Art } from "@/components/recommendations";
import { Select } from "@/components/ui/select";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import { compact } from "@/lib/format";
import { useView } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { champion, isGear, itemLabel, stat, STAT_PICTURES, useOverview } from "./labels";

/** Letter colours follow the ones players already know from the game. */
const LETTER: Record<string, string> = {
  D: "text-mute", C: "text-q-c", B: "text-q-b", A: "text-q-a", S: "text-q-s", SS: "text-q-ss", SSS: "text-q-ss",
};

export function Quality({ letter }: { letter: string }) {
  return <span className={cn("font-semibold", LETTER[letter])}>{letter}</span>;
}

const TILE = { sm: [36, "size-9 rounded-md"], md: [48, "size-12 rounded-lg"], lg: [64, "size-16 rounded-lg"], xl: [96, "size-24 rounded-xl"] } as const;

/** Item as a slot: art, letter, refine and stack size. The name is the caller's job or the label's. */
export function ItemTile({ item, size = "md", className }: { item: Item | undefined; size?: keyof typeof TILE; className?: string }) {
  const [px, box] = TILE[size];
  if (!item) return <span className={cn("block shrink-0 border border-dashed border-line-strong", box, className)} />;
  const chip = "absolute grid h-4.5 min-w-4.5 place-items-center rounded-[5px] border border-line bg-card px-1 text-[11px] leading-none font-semibold";
  return (
    <span className={cn("relative block shrink-0 bg-inset", box, className)}>
      <span className="grid size-full place-items-center overflow-hidden rounded-[inherit]">
        <Picture src={`item/${item.itemId}`} size={px} fallback={<span className="px-1 text-center text-[11px] leading-3 text-mute">{item.name.slice(0, 12)}</span>} />
      </span>
      {isGear(item) && <span className={cn(chip, "-top-1 -left-1", LETTER[item.quality])}>{item.quality}</span>}
      {item.refine > 0 && <span className={cn(chip, "-right-1 -bottom-1")}>+{item.refine}</span>}
      {item.count > 1 && <span className={cn(chip, "-right-1 -bottom-1 text-soft")}>{compact(item.count)}</span>}
      {item.locked && <Lock aria-label="trancado" className="absolute -top-1 -right-1 size-4.5 rounded-[5px] border border-line bg-card p-0.5 text-soft" />}
    </span>
  );
}

export function ItemTip({ item, children, note }: { item: Item; children: ReactNode; note?: string }) {
  return (
    <Tooltip content={<><strong className="font-semibold">{itemLabel(item)}</strong>{statLine(item) && <span className="block opacity-80">{statLine(item)}</span>}{note && <span className="mt-1 block opacity-80">{note}</span>}</>}>
      {children}
    </Tooltip>
  );
}

export function ItemLine({ item, detail }: { item: Item; detail?: ReactNode }) {
  return (
    <span className="flex min-w-0 items-center gap-3.5">
      <ItemTile item={item} />
      <span className="min-w-0">
        <span className="block font-medium">{item.name}{item.refine > 0 && ` +${item.refine}`}</span>
        <span className="block text-[13px] text-mute">{detail ?? statLine(item)}</span>
      </span>
    </span>
  );
}

export const statLine = (item: Item) =>
  Object.entries(item.stats).map(([k, v]) => stat(k, v, true)).map(([l, v]) => `${v} ${l.toLowerCase()}`).join(", ");

export function StatIcon({ name }: { name: string }) {
  const src = STAT_PICTURES[name];
  return src ? <Picture src={`stat/${src}`} size={16} className="[image-rendering:auto]" fallback={<span className="size-4" />} /> : <span className="size-4" />;
}

export function Portrait({ id, size = 42, className }: { id: string; size?: number; className?: string }) {
  return (
    <span className={cn("grid shrink-0 place-items-center overflow-hidden rounded-full bg-inset", className)} style={{ width: size, height: size }}>
      <Picture src={`champion/${id}`} size={size} fallback={<span className="font-medium text-mute uppercase">{id.slice(0, 2)}</span>} />
    </span>
  );
}

/** Portrait inside a ring that fills towards the next level. */
export function LevelRing({ c, size = 63 }: { c: ChampionSummary; size?: number }) {
  const share = c.team && c.team.xpToLevel > 0 ? Math.min(1, c.team.xp / c.team.xpToLevel) : 0;
  const box = size + 10;
  const r = box / 2 - 1.5;
  const length = 2 * Math.PI * r;
  return (
    <span className="relative grid shrink-0 place-items-center" style={{ width: box, height: box }}
      {...(c.team && { role: "meter", "aria-label": "Experiência", "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": Math.round(share * 100) })}>
      <svg className="absolute inset-0 -rotate-90" viewBox={`0 0 ${box} ${box}`} aria-hidden>
        <circle cx={box / 2} cy={box / 2} r={r} fill="none" stroke="var(--line)" strokeWidth="3" />
        {share > 0 && <circle cx={box / 2} cy={box / 2} r={r} fill="none" stroke="var(--accent)" strokeWidth="3" strokeLinecap="round" strokeDasharray={`${share * length} ${length}`} />}
      </svg>
      <Portrait id={c.id} size={size} />
      <span className="absolute -bottom-1 rounded-full border border-line bg-card px-1.5 text-[12px] leading-4.5 font-semibold">{c.level}</span>
    </span>
  );
}

/** Map of the zone as a backdrop that fades into the surface below it. */
export function ZoneArt({ id, className }: { id: string | null | undefined; className?: string }) {
  return (
    <span aria-hidden className={cn("block overflow-hidden bg-inset", className)}>
      {id && <Picture src={`zone/${id}`} className="size-full object-cover" />}
    </span>
  );
}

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
  return <Select label="Campeão" className="w-56" value={id} onChange={select} options={list.map((c) => [c.id, `${champion(names, c.id)}, nível ${c.level}`, <Portrait key={c.id} id={c.id} size={21} />] as const)} />;
}

/** Draws recommendations with the player's own items, champions, skills and zones. */
export function useArt(): Art {
  const items = useView<InventoryView>("inventory").data?.items;
  const names = useOverview().data?.names;
  const find = (id: string) => items?.find((s) => s.item.id === id)?.item;
  const picture = (key: string, size: number) => <Picture key={key} src={key} size={size} className="rounded-lg object-cover" />;
  const step = (s: Step, rec: Recommendation) => {
    const owned = s.entityIds.flatMap((id) => find(id) ?? []);
    if (owned.length > 0) {
      // Gear steps list what goes in, then what comes out: draw them as "old → new".
      const swap = rec.category === "gear" && owned.length === 2;
      return (
        <span className="flex shrink-0 items-center gap-2.5">
          {(swap ? [owned[1]!, owned[0]!] : owned.slice(0, 3)).map((item, i) => (
            <span key={item.id} className="flex items-center gap-2.5">
              {swap && i === 1 && <ArrowRight aria-hidden className="size-4 text-mute" />}
              <ItemTip item={item}><span tabIndex={-1}><ItemTile item={item} className={cn(swap && i === 0 && "opacity-60")} /></span></ItemTip>
            </span>
          ))}
        </span>
      );
    }
    const key = s.entityIds.find((id) => id.includes("/"));
    return key ? picture(key, 42) : null;
  };
  const cover = (rec: Recommendation) => {
    if (rec.championIds.length > 0) return <Portrait id={rec.championIds[0]!} size={42} />;
    const entities = rec.steps.flatMap((s) => s.entityIds);
    const item = entities.map(find).find((i) => i !== undefined);
    if (item) return <span className="grid size-10.5 place-items-center overflow-hidden rounded-full bg-inset"><Picture src={`item/${item.itemId}`} size={32} /></span>;
    const key = entities.find((id) => id.includes("/"));
    if (key) return picture(key, 42);
    const Icon = rec.category === "craft" ? Hammer : Target;
    return <span className="grid size-10.5 place-items-center rounded-full bg-inset text-soft"><Icon className="size-4.5" /></span>;
  };
  return { step, cover, name: (id) => champion(names, id) };
}
