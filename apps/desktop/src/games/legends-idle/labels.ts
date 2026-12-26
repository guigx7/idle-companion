import type { Destination, Item, Names } from "@idle-companion/game-contracts";
import { dec } from "@/lib/format";
import { useProfile, useGames, useView } from "@/lib/queries";
import type { Overview } from "@idle-companion/game-contracts";

export const QUALITIES = ["D", "C", "B", "A", "S", "SS", "SSS"] as const;
export const TIERS: Record<string, string> = {
  basic: "Básico", epic: "Épico", legendary: "Lendário", boots: "Botas", junk: "Venda", consumable: "Consumível",
};
export const LOCATIONS: Record<string, string> = { bag: "Mochila", bank: "Baú", worn: "Equipado" };
export const DESTINATIONS: Record<Destination, string> = {
  worn: "Em uso", equip: "Equipar", keep: "Guardar", merge: "Juntar", melt: "Derreter", sell: "Vender",
};

/** `share` values are fractions shown as a percentage. */
const STATS: Record<string, [label: string, share?: boolean]> = {
  hp: ["Vida"], maxHp: ["Vida"], ad: ["Dano de ataque"], ap: ["Poder de habilidade"], armor: ["Armadura"],
  mr: ["Resistência mágica"], attackSpeed: ["Velocidade de ataque"], critChance: ["Chance de crítico", true],
  critDamage: ["Dano crítico", true], abilityHaste: ["Aceleração de habilidade"],
  basicAbilityHaste: ["Aceleração de habilidade básica"], lethality: ["Letalidade"],
  armorPenPct: ["Penetração de armadura", true], magicPen: ["Penetração mágica"],
  magicPenPct: ["Penetração mágica (%)", true], lifeSteal: ["Roubo de vida", true], omnivamp: ["Vampirismo universal", true],
  moveSpeed: ["Velocidade de movimento"], moveSpeedPct: ["Velocidade de movimento (%)", true], mana: ["Mana"],
  maxMana: ["Mana"], manaRegen5: ["Mana a cada 5 s"], hpRegen: ["Regeneração de vida"], tenacity: ["Tenacidade", true],
};

/** File names published by the wiki. */
export const STAT_PICTURES: Record<string, string> = {
  hp: "Health", maxHp: "Health", ad: "Attack_damage", ap: "Ability_power", armor: "Armor", mr: "Magic_resistance", attackSpeed: "Attack_speed",
  critChance: "Critical_strike_chance", critDamage: "Critical_strike_damage", abilityHaste: "Ability_haste", basicAbilityHaste: "Ability_haste",
  lethality: "Armor_penetration", armorPenPct: "Armor_penetration", magicPen: "Magic_penetration", magicPenPct: "Magic_penetration",
  lifeSteal: "Life_steal", omnivamp: "Omnivamp", moveSpeed: "Movement_speed", moveSpeedPct: "Movement_speed", mana: "Mana", maxMana: "Mana",
  manaRegen5: "Mana_regeneration", hpRegen: "Health_regeneration", tenacity: "Tenacity",
};

export function stat(key: string, value: number | undefined, onItem = false): [string, string] {
  const [label, share] = STATS[key] ?? [key];
  if (value === undefined) return [label, "—"];
  // Items carry attack speed as a fraction of the base; the champion sheet carries attacks per second.
  if (share || (onItem && key === "attackSpeed")) return [label, `${dec(value * 100)}%`];
  if (key === "attackSpeed") return [label, `${value.toLocaleString("pt-BR", { maximumFractionDigits: 2 })}/s`];
  return [label, dec(value)];
}

export const isGear = (item: Item) => item.tier !== "junk" && item.tier !== "consumable";
export const itemLabel = (item: Item) =>
  `${item.name}${!isGear(item) ? "" : ` ${item.quality}${item.refine ? ` +${item.refine}` : ""}`}${item.count > 1 ? ` ×${item.count}` : ""}`;
export const band = (item: Item) =>
  item.bandBorn === null && item.bandRaised === null ? null : Math.max(item.bandBorn ?? 0, item.bandRaised ?? 0);

export const champion = (names: Names | undefined, id: string) => names?.champions[id] ?? id;
export const zone = (names: Names | undefined, id: string | null | undefined) => (id ? (names?.zones[id] ?? id) : "—");

export const useOverview = () => useView<Overview>("overview");

export function useObjectives(): [string, string][] {
  const profile = useProfile();
  return useGames().data?.find((g) => g.descriptor.id === profile?.gameId)?.descriptor.objectives ?? [];
}
