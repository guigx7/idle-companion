import { isTauri } from "@tauri-apps/api/core";
import { type ReactNode, useState } from "react";
import { cn } from "@/lib/cn";
import { useUi } from "@/lib/store";

const BASE = !isTauri() ? "/__picture" : navigator.userAgent.includes("Windows") ? "http://picture.localhost" : "picture://localhost";

interface Props {
  /** `kind/name`, resolved by the game's knowledge source and cached on this computer. */
  src: string;
  size?: number;
  className?: string;
  /** Shown while offline or when the source has no such picture. */
  fallback?: ReactNode;
}

/** Game art is decorative here: the name is always written next to it or in the control's label. */
export function Picture({ src, size, className, fallback = null }: Props) {
  const gameId = useUi((s) => s.gameId);
  const [failed, setFailed] = useState<string | null>(null);
  if (!gameId || failed === src) return fallback;
  return (
    <img src={`${BASE}/${gameId}/${src}`} alt="" width={size} height={size} draggable={false} loading="lazy" onError={() => setFailed(src)}
      className={cn("pixel shrink-0 select-none", className)} style={size ? { width: size, height: size } : undefined} />
  );
}
