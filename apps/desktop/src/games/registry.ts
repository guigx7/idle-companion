import type { Capability } from "@idle-companion/game-contracts";
import { type ComponentType, lazy } from "react";

/** What a game module contributes to the shell. The shell itself knows no game rule. */
export interface GameModule {
  screens: Record<string, ComponentType>;
  /** Compact status shown in the header. */
  Header?: ComponentType;
}

export interface NavEntry {
  id: string;
  label: string;
  /** Hidden unless the game declares it. */
  needs?: Capability;
}

export const GAME_SCREENS: NavEntry[] = [
  { id: "dashboard", label: "O que fazer agora" },
  { id: "champions", label: "Campeões", needs: "roster" },
  { id: "inventory", label: "Inventário", needs: "inventory" },
  { id: "builds", label: "Builds", needs: "gear" },
  { id: "craft", label: "Ornn", needs: "crafting" },
  { id: "hunts", label: "Caçadas", needs: "activity_tracking" },
];

const li = () => import("./legends-idle/index");

export const MODULES: Record<string, GameModule> = {
  "legends-idle": {
    Header: lazy(async () => ({ default: (await li()).Focused })),
    screens: {
      dashboard: lazy(async () => ({ default: (await li()).Dashboard })),
      champions: lazy(async () => ({ default: (await li()).Champions })),
      inventory: lazy(async () => ({ default: (await li()).Inventory })),
      builds: lazy(async () => ({ default: (await li()).Builds })),
      craft: lazy(async () => ({ default: (await li()).Ornn })),
      hunts: lazy(async () => ({ default: (await li()).Hunts })),
    },
  },
};

