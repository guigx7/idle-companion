import { useState } from "react";
import { compact, int } from "@/lib/format";

export interface Point {
  key: string;
  label: string;
  value: number;
  detail: string[];
}

const HEIGHT = 200;
const LEFT = 52;
const BOTTOM = 24;

function niceMax(value: number): number {
  const step = 10 ** Math.floor(Math.log10(Math.max(value, 1)));
  return ([1, 2, 2.5, 5, 10].find((m) => m * step >= value) ?? 10) * step;
}

/** One measure over time. The same numbers are in the table next to it. */
export function Columns({ points, unit, title }: { points: Point[]; unit: string; title: string }) {
  const [active, setActive] = useState<number | null>(null);
  const max = niceMax(Math.max(...points.map((p) => p.value)));
  const width = 720;
  const band = (width - LEFT) / points.length;
  const bar = Math.min(24, band - 2);
  const y = (v: number) => HEIGHT - BOTTOM - (v / max) * (HEIGHT - BOTTOM - 12);
  const every = Math.ceil(points.length / 8);
  const selected = active === null ? undefined : points[active];
  return (
    <figure className="relative">
      <figcaption className="mb-2 text-[13px] text-soft">{title}</figcaption>
      <svg viewBox={`0 0 ${width} ${HEIGHT}`} className="w-full" role="img" aria-label={`${title}. ${points.length} sessões, máximo de ${int(Math.max(...points.map((p) => p.value)))} ${unit}.`}>
        {[0, 0.5, 1].map((t) => (
          <g key={t}>
            <line x1={LEFT} x2={width} y1={y(max * t)} y2={y(max * t)} stroke="var(--color-line)" />
            <text x={LEFT - 8} y={y(max * t) + 4} textAnchor="end" fontSize="11" fill="var(--color-soft)">{compact(max * t)}</text>
          </g>
        ))}
        {points.map((p, i) => {
          const x = LEFT + band * i + (band - bar) / 2;
          const top = y(p.value);
          const h = HEIGHT - BOTTOM - top;
          const r = Math.min(4, h, bar / 2);
          return (
            <g key={p.key} onPointerEnter={() => setActive(i)} onPointerLeave={() => setActive(null)}>
              <rect x={LEFT + band * i} y={0} width={band} height={HEIGHT - BOTTOM} fill="transparent" />
              <path d={`M${x} ${HEIGHT - BOTTOM}v${-(h - r)}q0 ${-r} ${r} ${-r}h${bar - 2 * r}q${r} 0 ${r} ${r}v${h - r}z`}
                fill="var(--color-steel)" opacity={active === null || active === i ? 1 : 0.45} />
              {i % every === 0 && <text x={x + bar / 2} y={HEIGHT - 6} textAnchor="middle" fontSize="11" fill="var(--color-soft)">{p.label}</text>}
            </g>
          );
        })}
      </svg>
      {selected && active !== null && (
        <div role="tooltip" className="pointer-events-none absolute top-6 z-10 rounded-md border border-line bg-raised px-3 py-2 text-[13px] shadow-lg shadow-black/40"
          style={active < points.length / 2 ? { left: `${((LEFT + band * (active + 1)) / width) * 100}%` } : { right: `${(1 - (LEFT + band * active) / width) * 100}%` }}>
          <strong>{int(selected.value)} {unit}</strong>
          {selected.detail.map((d) => <div key={d} className="text-soft">{d}</div>)}
        </div>
      )}
    </figure>
  );
}
