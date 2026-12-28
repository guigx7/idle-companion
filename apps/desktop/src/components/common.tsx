import type { UseQueryResult } from "@tanstack/react-query";
import { ArrowUpRight, CircleAlert, Info, TriangleAlert } from "lucide-react";
import { type ComponentProps, type ReactNode, useState } from "react";
import { api, errorText } from "@/lib/api";
import { cn } from "@/lib/cn";
import { useUi } from "@/lib/store";
import { Button } from "./ui/button";

export function Screen({ title, lead, actions, figure, children }: { figure?: ReactNode; title: ReactNode; lead?: ReactNode; actions?: ReactNode; children: ReactNode }) {
  return (
    <div className="mx-auto max-w-[1240px] animate-fade px-8 pt-8 pb-16">
      <div className="mb-8 flex flex-wrap items-end justify-between gap-x-8 gap-y-4">
        <div className="flex items-center gap-5">
          {figure}
          <div>
            <h1>{title}</h1>
            {lead && <p className="mt-1 max-w-[68ch] text-[15px] leading-6 text-soft">{lead}</p>}
          </div>
        </div>
        {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
      </div>
      {children}
    </div>
  );
}

export function Card({ className, ...props }: ComponentProps<"section">) {
  return <section className={cn("rounded-xl border border-line bg-card shadow-card", className)} {...props} />;
}

/** Card with a titled header row and hairline-separated content. */
export function Panel({ title, aside, className, children }: { title: ReactNode; aside?: ReactNode; className?: string; children: ReactNode }) {
  return (
    <Card>
      <div className="flex min-h-13 items-center justify-between gap-3 border-b border-line px-5 py-2">
        <h2>{title}</h2>
        {aside && <div className="text-[13px] text-mute">{aside}</div>}
      </div>
      <div className={cn("p-5", className)}>{children}</div>
    </Card>
  );
}

export function Empty({ title, children, action, icon }: { title: string; children?: ReactNode; action?: ReactNode; icon?: ReactNode }) {
  return (
    <div className="flex flex-col items-center rounded-xl border border-dashed border-line-strong px-6 py-12 text-center">
      {icon && <div className="mb-4 text-mute [&_svg]:size-6">{icon}</div>}
      <h2>{title}</h2>
      {children && <p className="mt-1 max-w-[52ch] text-soft">{children}</p>}
      {action && <div className="mt-5 flex gap-2">{action}</div>}
    </div>
  );
}

export function Loading() {
  return (
    <div role="status" aria-label="Carregando" className="mx-auto max-w-[1240px] space-y-4 px-8 pt-8">
      {["h-10 w-72", "h-24", "h-64"].map((size) => (
        <div key={size} className={cn("animate-shimmer rounded-xl bg-[linear-gradient(90deg,var(--inset)_25%,var(--line)_50%,var(--inset)_75%)] bg-[length:200%_100%]", size)} />
      ))}
    </div>
  );
}

/** Loading, failure and data states of a query in one place. */
export function Loaded<T>({ query, children }: { query: UseQueryResult<T>; children: (data: NonNullable<T>) => ReactNode }) {
  if (query.data !== undefined && query.data !== null) return children(query.data);
  if (query.isPending) return <Loading />;
  return (
    <div className="p-8">
      {query.isError ? (
        <Empty title="Não foi possível abrir esta tela" icon={<CircleAlert />} action={<Button onClick={() => void query.refetch()}>Tentar de novo</Button>}>{errorText(query.error)}</Empty>
      ) : <Empty title="Ainda não há dados para mostrar" />}
    </div>
  );
}

export function Note({ kind = "info", children }: { kind?: "info" | "warn" | "bad"; children: ReactNode }) {
  const Icon = kind === "info" ? Info : TriangleAlert;
  const color = { info: "text-mute", warn: "text-warn", bad: "text-bad" }[kind];
  return (
    <p className="flex gap-2 text-[13px] text-soft">
      <Icon className={cn("mt-0.5 size-4 shrink-0", color)} /> <span>{children}</span>
    </p>
  );
}

export function Fact({ label, children, title, icon }: { label: string; children: ReactNode; title?: string; icon?: ReactNode }) {
  return (
    <div title={title}>
      <dt className="flex items-center gap-1.5 text-[13px] text-mute">{icon}{label}</dt>
      <dd className="mt-0.5 text-[15px] font-medium">{children}</dd>
    </div>
  );
}

/** Headline numbers in one hairline-divided strip. */
export function Stats({ items }: { items: { label: string; value: ReactNode; hint?: ReactNode; icon?: ReactNode; title?: string }[] }) {
  return (
    <Card className="overflow-hidden">
      <dl className="-mr-px -mb-px grid grid-cols-[repeat(auto-fit,minmax(150px,1fr))]">
        {items.map((s) => (
          <div key={s.label} title={s.title} className="border-r border-b border-line px-5 py-4">
            <dt className="flex h-6 items-center gap-2 text-[13px] text-mute">{s.icon}{s.label}</dt>
            <dd className="mt-1 text-[24px] leading-8 font-semibold tracking-[-0.04em]">{s.value}</dd>
            {s.hint && <dd className="text-[13px] text-mute">{s.hint}</dd>}
          </div>
        ))}
      </dl>
    </Card>
  );
}

type MeterTone = "ink" | "accent" | "good" | "bad";
const FILL: Record<MeterTone, string> = { ink: "bg-ink", accent: "bg-accent", good: "bg-good", bad: "bg-bad" };

export function Meter({ value, max, label, tone = "ink", className }: { value: number; max: number; label: string; tone?: MeterTone; className?: string }) {
  const share = max > 0 ? Math.min(1, Math.max(0, value / max)) : 0;
  return (
    <div role="meter" aria-label={label} aria-valuenow={value} aria-valuemin={0} aria-valuemax={max} className={cn("h-1 overflow-hidden rounded-full bg-line", className)}>
      <div className={cn("h-full rounded-full transition-[width] duration-500", FILL[tone])} style={{ width: `${share * 100}%` }} />
    </div>
  );
}

export function Site({ url, children }: { url: string; children: ReactNode }) {
  const notify = useUi((s) => s.notify);
  return (
    <button type="button" onClick={() => api.openSite(url).catch((e: unknown) => notify(errorText(e), true))}
      className="inline-flex items-center gap-0.5 text-left font-medium text-accent hover:underline hover:underline-offset-4">
      {children} <ArrowUpRight className="size-3.5 shrink-0" aria-label="abre no navegador" />
    </button>
  );
}

export const field = "flex h-9 items-center rounded-md border border-line bg-card px-3 shadow-card transition-colors placeholder:text-mute hover:border-line-strong focus-within:border-ink focus:border-ink focus:outline-none";

/** Number field that saves on blur or Enter; empty means "not informed". */
export function NumberField({ label, value, onSave, suffix }: { label: string; value: number | null | undefined; onSave: (n: number | null) => void; suffix?: string }) {
  const saved = value?.toLocaleString("pt-BR") ?? "";
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft === null) return;
    setDraft(null);
    const parsed = draft.trim() === "" ? null : Number(draft.replace(/\./g, "").replace(",", "."));
    if ((parsed === null || (Number.isFinite(parsed) && parsed >= 0)) && parsed !== (value ?? null)) onSave(parsed);
  };
  return (
    <label className="block">
      <span className="mb-1.5 block text-[13px] text-soft">{label}</span>
      <span className={field}>
        <input inputMode="numeric" value={draft ?? saved} placeholder="0" onChange={(e) => setDraft(e.target.value)} onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} className="w-full min-w-0 bg-transparent outline-none placeholder:text-mute" />
        {suffix && <span className="text-mute">{suffix}</span>}
      </span>
    </label>
  );
}

export const cell = "px-5 py-3 text-left align-middle";
export function Table({ head, children }: { head: ReactNode[]; children: ReactNode }) {
  return (
    <Card className="overflow-hidden">
      <div className="scroll-thin overflow-x-auto">
        <table className="w-full border-collapse [&_tbody_tr]:border-t [&_tbody_tr]:border-line">
          <thead className="bg-base">
            <tr>{head.map((h, i) => <th key={i} scope="col" className={cn(cell, "py-2.5 text-[13px] font-normal whitespace-nowrap text-mute")}>{h}</th>)}</tr>
          </thead>
          <tbody>{children}</tbody>
        </table>
      </div>
    </Card>
  );
}
