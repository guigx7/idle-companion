const integer = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });
const decimal = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 });
const compactFormat = new Intl.NumberFormat("pt-BR", { notation: "compact", maximumFractionDigits: 1 });

/** Unknown values are shown as such, never as zero. */
export const UNKNOWN = "não lido";

type Maybe = number | null | undefined;
const known = (n: Maybe): n is number => n !== null && n !== undefined && Number.isFinite(n);

export const int = (n: Maybe) => (known(n) ? integer.format(n) : UNKNOWN);
export const dec = (n: Maybe) => (known(n) ? decimal.format(n) : UNKNOWN);
export const compact = (n: Maybe) => (known(n) ? (Math.abs(n) < 10_000 ? int(n) : compactFormat.format(n)) : UNKNOWN);
export const pct = (share: Maybe) => (known(share) ? `${decimal.format(share * 100)}%` : UNKNOWN);
export const change = (share: Maybe) => (known(share) ? `${share > 0 ? "+" : ""}${decimal.format(share * 100)}%` : UNKNOWN);

export function duration(hours: Maybe): string {
  if (!known(hours)) return UNKNOWN;
  const minutes = Math.round(hours * 60);
  if (minutes < 60) return `${minutes} min`;
  if (minutes < 48 * 60) return `${Math.floor(minutes / 60)} h ${minutes % 60 ? `${minutes % 60} min` : ""}`.trim();
  return `${int(hours / 24)} dias`;
}

export function ago(at: Maybe, now = Date.now()): string {
  if (!known(at) || at <= 0) return "nunca";
  const seconds = Math.max(0, (now - at) / 1000);
  if (seconds < 60) return "agora há pouco";
  return `há ${duration(seconds / 3600)}`;
}

export const dateTime = (at: number) =>
  new Date(at).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });

export const search = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Data younger than this means the game is open right now. */
export const LIVE_MS = 60_000;
