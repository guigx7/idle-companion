import { CircleAlert, ExternalLink, LoaderCircle, TriangleAlert } from "lucide-react";
import { type ComponentProps, type ReactNode, useState } from "react";
import type { UseQueryResult } from "@tanstack/react-query";
import { api, errorText } from "@/lib/api";
import { cn } from "@/lib/cn";
import { useUi } from "@/lib/store";
import { Button } from "./ui/button";

export function Screen({ title, lead, actions, children }: { title: string; lead?: ReactNode; actions?: ReactNode; children: ReactNode }) {
  return (
    <div className="mx-auto max-w-[1280px] px-8 py-7">
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1>{title}</h1>
          {lead && <p className="mt-1 max-w-[72ch] text-soft">{lead}</p>}
        </div>
        {actions}
      </div>
      {children}
    </div>
  );
}

export function Panel({ className, ...props }: ComponentProps<"section">) {
  return <section className={cn("rounded-lg bg-panel p-5", className)} {...props} />;
}

export function Empty({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="max-w-[60ch] py-8">
      <h2>{title}</h2>
      {children && <p className="mt-1.5 text-soft">{children}</p>}
      {action && <div className="mt-4 flex gap-2">{action}</div>}
    </div>
  );
}

export function Loading({ children = "Carregando…" }: { children?: ReactNode }) {
  return (
    <p role="status" className="flex items-center gap-2 py-8 text-soft">
      <LoaderCircle className="size-4 animate-spin" /> {children}
    </p>
  );
}

/** Loading, failure and data states of a query in one place. */
export function Loaded<T>({ query, children }: { query: UseQueryResult<T>; children: (data: NonNullable<T>) => ReactNode }) {
  if (query.data !== undefined && query.data !== null) return children(query.data);
  if (query.isError) {
    return (
      <Empty title="Não foi possível abrir esta tela" action={<Button onClick={() => void query.refetch()}>Tentar de novo</Button>}>
        {errorText(query.error)}
      </Empty>
    );
  }
  if (query.isPending) return <Loading />;
  return <Empty title="Ainda não há dados para mostrar" />;
}

export function Note({ kind = "info", children }: { kind?: "info" | "warn" | "bad"; children: ReactNode }) {
  const Icon = kind === "info" ? CircleAlert : TriangleAlert;
  const color = { info: "text-steel", warn: "text-warn", bad: "text-bad" }[kind];
  return (
    <p className="flex gap-2 text-[13px] text-soft">
      <Icon className={cn("mt-0.5 size-4 shrink-0", color)} /> <span>{children}</span>
    </p>
  );
}

export function Fact({ label, children, title }: { label: string; children: ReactNode; title?: string }) {
  return (
    <div title={title}>
      <dt className="text-[13px] text-soft">{label}</dt>
      <dd className="text-[15px] font-medium">{children}</dd>
    </div>
  );
}

export function Meter({ value, max, label, tone = "steel" }: { value: number; max: number; label: string; tone?: "steel" | "good" | "bad" }) {
  const share = max > 0 ? Math.min(1, Math.max(0, value / max)) : 0;
  const color = { steel: "bg-steel", good: "bg-good", bad: "bg-bad" }[tone];
  return (
    <div role="meter" aria-label={label} aria-valuenow={value} aria-valuemin={0} aria-valuemax={max} className="h-1.5 overflow-hidden rounded-full bg-line">
      <div className={cn("h-full rounded-full", color)} style={{ width: `${share * 100}%` }} />
    </div>
  );
}

export function Site({ url, children }: { url: string; children: ReactNode }) {
  const notify = useUi((s) => s.notify);
  return (
    <button type="button" onClick={() => api.openSite(url).catch((e: unknown) => notify(errorText(e), true))}
      className="inline-flex items-center gap-1 text-left text-steel underline decoration-steel/40 underline-offset-3 hover:decoration-steel">
      {children} <ExternalLink className="size-3.5 shrink-0" aria-label="abre no navegador" />
    </button>
  );
}

/** Number field that saves on blur or Enter; empty means "not informed". */
export function NumberField({ label, value, onSave, suffix }: { label: string; value: number | null | undefined; onSave: (n: number | null) => void; suffix?: string }) {
  const saved = value?.toLocaleString("pt-BR", { useGrouping: false }) ?? "";
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft === null) return;
    setDraft(null);
    const parsed = draft.trim() === "" ? null : Number(draft.replace(/\./g, "").replace(",", "."));
    if ((parsed === null || (Number.isFinite(parsed) && parsed >= 0)) && parsed !== (value ?? null)) onSave(parsed);
  };
  return (
    <label className="block">
      <span className="mb-1 block text-[13px] text-soft">{label}</span>
      <span className="flex h-9 items-center rounded-md border border-line bg-base px-3 focus-within:border-brass">
        <input inputMode="numeric" value={draft ?? saved} onChange={(e) => setDraft(e.target.value)} onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} className="w-full min-w-0 bg-transparent outline-none" />
        {suffix && <span className="text-soft">{suffix}</span>}
      </span>
    </label>
  );
}

export const cell = "py-2 pr-4 text-left align-top";
export function Table({ head, children }: { head: ReactNode[]; children: ReactNode }) {
  return (
    <div className="scroll-thin overflow-x-auto">
      <table className="w-full border-collapse [&_tbody_tr]:border-t [&_tbody_tr]:border-line">
        <thead><tr>{head.map((h, i) => <th key={i} scope="col" className={cn(cell, "text-[13px] font-normal text-soft")}>{h}</th>)}</tr></thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}
