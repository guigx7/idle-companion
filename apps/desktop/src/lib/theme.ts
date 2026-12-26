import { create } from "zustand";

export type Theme = "system" | "light" | "dark";
const KEY = "theme";
const system = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;

function apply(theme: Theme): void {
  document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && system?.matches === true));
}
function saved(): Theme {
  const value = localStorage.getItem(KEY);
  return value === "light" || value === "dark" ? value : "system";
}

export const useTheme = create<{ theme: Theme; setTheme: (theme: Theme) => void }>((set) => ({
  theme: saved(),
  setTheme: (theme) => {
    localStorage.setItem(KEY, theme);
    apply(theme);
    set({ theme });
  },
}));

/** Called before the first paint. */
export function startTheme(): void {
  apply(saved());
  system?.addEventListener("change", () => apply(useTheme.getState().theme));
}
