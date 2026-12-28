import { cn } from "@/lib/cn";
import { COLORS, FULL, HEAD } from "./robot-sprite";

const layers = (sprite: Record<string, string>) => Object.entries(sprite).map(([c, d]) => <path key={c} d={d} fill={COLORS[c]} />);

/** The companion's face, for small places. */
export function Mark({ className }: { className?: string }) {
  return <svg viewBox="0 0 16 16" shapeRendering="crispEdges" className={cn("size-6", className)} aria-hidden>{layers(HEAD)}</svg>;
}

/** `calm`: nothing pending. `busy`: there is something to do. `alert`: urgent. `asleep`: the game is out of sight. */
export type Mood = "calm" | "busy" | "alert" | "asleep";

const EYES = [7, 13];

/** The whole robot. Only the eyes and the antenna ever move, and they carry meaning. */
export function Robot({ mood = "calm", scale = 3, className }: { mood?: Mood; scale?: number; className?: string }) {
  const asleep = mood === "asleep";
  return (
    <svg viewBox="0 0 22 26" width={22 * scale} height={26 * scale} shapeRendering="crispEdges" className={cn("shrink-0", className)} aria-hidden>
      {layers(FULL)}
      {asleep ? (
        <>
          <path d="M7 10h8v4h-8zM9 13h4v2h-4z" fill={COLORS.v} />
          {EYES.map((x) => <rect key={x} x={x} y={11} width={2} height={1} fill={COLORS.s} />)}
          <rect x={10} y={13} width={2} height={1} fill={COLORS.s} />
          <rect x={9} y={1} width={4} height={2} fill={COLORS.s} />
        </>
      ) : (
        <>
          {EYES.map((x) => <rect key={x} x={x} y={10} width={2} height={1} fill={COLORS.v} className="animate-blink" />)}
          {mood === "alert" && <rect x={9} y={1} width={4} height={2} fill="#ff5a5f" className="animate-beacon" />}
        </>
      )}
    </svg>
  );
}
