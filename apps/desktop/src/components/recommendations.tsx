import type { Category, Confidence, Evidence, Recommendation, RecommendationState, TrackedRecommendation } from "@idle-companion/game-contracts";
import { Check, Undo2, X } from "lucide-react";
import { useState } from "react";
import { cn } from "@/lib/cn";
import { ago, dec, int } from "@/lib/format";
import { useProfile, useRequest } from "@/lib/queries";
import { Empty, Fact, Note, Site } from "./common";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";

export const CATEGORY: Record<Category, string> = {
  gear: "Equipamento", talent: "Talentos", craft: "Ornn", hunt: "Caçada", progression: "Progresso", inventory: "Inventário",
};
const CONFIDENCE: Record<Confidence, string> = {
  high: "Confiança alta", medium: "Confiança média", low: "Confiança baixa", insufficient_data: "Dados insuficientes",
};
const EVIDENCE: Record<Evidence, string> = { observed: "observado", estimated: "estimado", unknown: "sem cálculo" };

const resource = (id: string) =>
  id === "gold" ? "de ouro" : id.startsWith("essence:") ? `essências ${id.slice(8)}` : id;

function Actions({ tracked }: { tracked: TrackedRecommendation }) {
  const profile = useProfile();
  const save = useRequest<"setRecommendationState">();
  const set = (state: RecommendationState) =>
    profile && save.mutate({ command: "setRecommendationState", profileId: profile.id, id: tracked.recommendation.id, state });
  if (tracked.state === "done" || tracked.state === "dismissed") {
    return <Button size="sm" onClick={() => set("open")}><Undo2 /> Reabrir</Button>;
  }
  return (
    <div className="flex gap-2">
      <Button size="sm" onClick={() => set("done")}><Check /> Marcar como feita</Button>
      <Button size="sm" variant="ghost" onClick={() => set("dismissed")}><X /> Dispensar</Button>
    </div>
  );
}

function Steps({ rec }: { rec: Recommendation }) {
  return (
    <ol className="space-y-2">
      {rec.steps.map((step, i) => (
        <li key={i} className="flex gap-3">
          {rec.steps.length > 1 && <span className="w-4 shrink-0 text-right text-soft">{i + 1}</span>}
          <span>
            {step.instruction}
            {step.prerequisites.map((p) => <span key={p} className="block text-[13px] text-warn">Antes: {p}</span>)}
          </span>
        </li>
      ))}
    </ol>
  );
}

function Details({ tracked }: { tracked: TrackedRecommendation }) {
  const rec = tracked.recommendation;
  return (
    <div className="space-y-5">
      <p className="text-soft">{rec.reason}</p>
      <Steps rec={rec} />
      {rec.effects.length > 0 && (
        <div>
          <h3 className="mb-2">O que muda</h3>
          <ul className="space-y-1">
            {rec.effects.map((e) => (
              <li key={e.metric}>
                {e.metric}: {e.before !== null && <>{dec(e.before)} para </>}{e.after === null ? "sem número" : `${dec(e.after)} ${e.unit}`}{" "}
                <span className="text-soft">({EVIDENCE[e.evidence]})</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      {rec.costs.length > 0 && (
        <div>
          <h3 className="mb-2">Custo médio</h3>
          {rec.costs.map((c) => <p key={c.resourceId}>{c.amount < 100 ? dec(c.amount) : int(c.amount)} {resource(c.resourceId)}</p>)}
        </div>
      )}
      {(rec.risks.length > 0 || rec.blockers.length > 0) && (
        <div className="space-y-2">
          <h3>Antes de fazer</h3>
          {rec.blockers.map((b) => <Note key={b} kind="bad">{b}</Note>)}
          {rec.risks.map((r) => <Note key={r} kind="warn">{r}</Note>)}
        </div>
      )}
      <dl className="grid grid-cols-2 gap-3 border-t border-line pt-4">
        <Fact label="Objetivo">{rec.objective}</Fact>
        <Fact label="Confiança">{CONFIDENCE[rec.confidence].replace("Confiança ", "")}</Fact>
        <Fact label="Dados de">{ago(rec.dataObservedAt)}</Fact>
        <Fact label="Regras" title={rec.ruleVersion}>{rec.ruleVersion.split("+")[0]}</Fact>
      </dl>
      {rec.sources.length > 0 && (
        <div className="space-y-1">
          <h3>Fontes</h3>
          {rec.sources.map((s) => {
            const url = s.url + (s.anchor ? `#${s.anchor}` : "");
            return <p key={url}><Site url={url}>{new URL(url).pathname + (s.anchor ? `#${s.anchor}` : "")}</Site></p>;
          })}
        </div>
      )}
      <Actions tracked={tracked} />
    </div>
  );
}

interface Props {
  items: TrackedRecommendation[];
  name: (championId: string) => string;
  /** Expands the first action: it answers "what now?" without a click. */
  highlight?: boolean;
  empty: string;
}

export function RecommendationList({ items, name, highlight, empty }: Props) {
  const [openId, setOpenId] = useState<string | null>(null);
  const [closed, setClosed] = useState(false);
  const isDone = (t: TrackedRecommendation) => t.state === "done" || t.state === "dismissed";
  const active = items.filter((t) => !isDone(t));
  const done = items.filter(isDone);
  const opened = items.find((t) => t.recommendation.id === openId);
  const first = highlight ? active[0] : undefined;
  const rest = first ? active.slice(1) : active;
  const meta = (r: Recommendation) => [CATEGORY[r.category], ...r.championIds.map(name)].join(", ");

  const row = (t: TrackedRecommendation, muted = false) => (
    <li key={t.recommendation.id}>
      <button type="button" onClick={() => setOpenId(t.recommendation.id)} className="flex w-full items-baseline gap-4 rounded-md px-3 py-2.5 text-left hover:bg-panel">
        <span className={cn("mt-1 size-2 shrink-0 self-start rounded-full translate-y-1", t.recommendation.priority === "critical" ? "bg-bad" : t.recommendation.priority === "high" ? "bg-brass" : "bg-line")} aria-hidden />
        <span className="min-w-0 flex-1">
          <span className={cn("block font-medium", muted && "text-soft line-through")}>{t.recommendation.title}</span>
          <span className="block text-[13px] text-soft">{meta(t.recommendation)}</span>
        </span>
        <span className="shrink-0 text-[13px] text-soft">{t.state === "blocked" ? "Bloqueada" : CONFIDENCE[t.recommendation.confidence]}</span>
      </button>
    </li>
  );

  return (
    <div>
      {active.length === 0 && <Empty title="Nada pendente">{empty}</Empty>}
      {first && (
        <article className="mb-4 rounded-lg border-l-4 border-brass bg-panel p-6">
          <h2 className="text-[28px] leading-[1.1] font-[720] [font-stretch:78%]">{first.recommendation.title}</h2>
          <p className="mt-2 mb-4 max-w-[68ch] text-soft">{first.recommendation.reason}</p>
          <Steps rec={first.recommendation} />
          <div className="mt-5 flex flex-wrap items-center justify-between gap-3">
            <Actions tracked={first} />
            <Button size="sm" variant="ghost" onClick={() => setOpenId(first.recommendation.id)}>Ver números e fontes</Button>
          </div>
        </article>
      )}
      <ol>{rest.map((t) => row(t))}</ol>
      {done.length > 0 && (
        <div className="mt-4">
          <Button size="sm" variant="ghost" aria-expanded={closed} onClick={() => setClosed(!closed)}>
            {closed ? "Esconder" : "Mostrar"} feitas e dispensadas ({done.length})
          </Button>
          {closed && <ol>{done.map((t) => row(t, true))}</ol>}
        </div>
      )}
      <Dialog side open={opened !== undefined} onClose={() => setOpenId(null)} title={opened?.recommendation.title ?? ""}>
        {opened && <Details tracked={opened} />}
      </Dialog>
    </div>
  );
}
