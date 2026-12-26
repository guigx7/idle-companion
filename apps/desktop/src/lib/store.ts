import { create } from "zustand";

/** Interface state only: everything about the player comes from the backend. */
interface Ui {
  screen: string;
  profileId: string | null;
  gameId: string | null;
  championId: string | null;
  notice: { text: string; bad: boolean } | null;
  go: (screen: string, championId?: string) => void;
  selectProfile: (id: string | null) => void;
  selectGame: (id: string) => void;
  selectChampion: (id: string | null) => void;
  notify: (text: string, bad?: boolean) => void;
  clearNotice: () => void;
}

export const useUi = create<Ui>((set) => ({
  screen: "dashboard",
  profileId: null,
  gameId: null,
  championId: null,
  notice: null,
  go: (screen, championId) => set((s) => ({ screen, championId: championId ?? s.championId })),
  selectProfile: (profileId) => set({ profileId, championId: null }),
  selectGame: (gameId) => set({ gameId, profileId: null, championId: null, screen: "dashboard" }),
  selectChampion: (championId) => set({ championId }),
  notify: (text, bad = false) => set({ notice: { text, bad } }),
  clearNotice: () => set({ notice: null }),
}));
