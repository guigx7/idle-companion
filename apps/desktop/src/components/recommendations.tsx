import type { Category, Confidence, Evidence, Recommendation, RecommendationState, Step, TrackedRecommendation } from "@idle-companion/game-contracts";
import { Check, ChevronRight, CircleCheck, Undo2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { cn } from "@/lib/cn";
import { ago, dec, int } from "@/lib/format";
import { useProfile, useRequest } from "@/lib/queries";
import { Card, Empty, Fact, Note, Site } from "./common";
import { Badge, type Tone } from "./ui/badge";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";

const CATEGORY: Record<Category, string> = {
  gear: "Equipamento", talent: "Talentos", craft: "Ornn", hunt: "Caçada", progression: "Progresso", inventory: "Inventário",
};
const CONFIDENCE: Record<Confidence, [string, Tone]> = {
  high: ["Confiança alta", "good"], medium: ["Confiança média", "neutral"], low: ["Confiança baixa", "warn"], insufficient_data: ["Dados insuficientes", "warn"],
};
const EVIDENCE: Record<Evidence, string> = { observed: "observado", estimated: "estimado", unknown: "sem cálculo" };

const resource = (id: string) =>
  id === "gold" ? "de ouro" : id.startsWith("essence:") ? `essências ${id.slice(8)}` : id;

/** How the game module draws what a recommendation talks about. */
export interface Art {
  /** Pictures for the entities of a step, in order. */
  step: (step: Step, rec: Recommendation) => ReactNode;
  /** Large picture for the whole action. */
  cover: (rec: Recommendation) => ReactNode;
  name: (championId: string) => string;
}

function Actions({ tracked }: { tracked: TrackedRecommendation }) {
  const profile = useProfile();
  const save = useRequest<"setRecommendationState">();
  const set = (state: RecommendationState) =>
    profile && save.mutate({ command: "setRecommendationState", profileId: profile.id, id: tracked.recommendation.id, state });
  if (tracked.state === "done" || tracked.state === "dismissed") {
    return <Button onClick={() => set("open")}><Undo2 /> Reabrir</Button>;
  }
  return (
    <>
      <Button variant="primary" onClick={() => set("done")}><Check /> Marcar como feita</Button>
      <Button onClick={() => set("dismissed")}>Dispensar</Button>
    </>
  );
}

function Steps({ rec, art, limit = Infinity }: { rec: Recommendation; art: Art; limit?: number }) {
  const hidden = rec.steps.length - limit;
  return (
    <>
      <ol className="space-y-3">
        {rec.steps.slice(0, limit).map((step, i) => {
          const picture = art.step(step, rec);
          return (
            <li key={i} className="flex items-center gap-3.5">
              {picture ?? (rec.steps.length > 1 && <span aria-hidden className="grid size-6 shrink-0 place-items-center rounded-full border border-line text-[12px] text-mute">{i + 1}</span>)}
              <span>
                {step.instruction}
                {step.prerequisites.map((p) => <span key={p} className="block text-[13px] text-warn">Antes: {p}</span>)}
              </span>
            </li>
          );
        })}
      </ol>
      {hidden > 0 && <p className="mt-3 text-[13px] text-mute">e mais {hidden}</p>}
    </>
  );
}

function Details({ tracked, art }: { tracked: TrackedRecommendation; art: Art }) {
  const rec = tracked.recommendation;
  const [confidence, tone] = CONFIDENCE[rec.confidence];
  return (
    <div className="space-y-6">
      <div className="flex flex-wrap gap-1.5"><Badge>{CATEGORY[rec.category]}</Badge><Badge tone={tone}>{confidence}</Badge></div>
      <p className="text-soft">{rec.reason}</p>
      <Steps rec={rec} art={art} />
      {(rec.effects.length > 0 || rec.costs.length > 0) && (
        <dl className="divide-y divide-line rounded-lg border border-line">
          {rec.effects.map((e) => (
            <div key={e.metric} className="flex items-baseline justify-between gap-4 px-4 py-2.5">
              <dt className="text-soft">{e.metric} <span className="text-mute">({EVIDENCE[e.evidence]})</span></dt>
              <dd className="text-right font-medium">{e.before !== null && <span className="text-mute">{dec(e.before)} → </span>}{e.after === null ? "sem número" : `${dec(e.after)} ${e.unit}`}</dd>
            </div>
          ))}
          {rec.costs.map((c) => (
            <div key={c.resourceId} className="flex items-baseline justify-between gap-4 px-4 py-2.5">
              <dt className="text-soft">Custo médio</dt><dd className="font-medium">{c.amount < 100 ? dec(c.amount) : int(c.amount)} {resource(c.resourceId)}</dd>
            </div>
          ))}
        </dl>
      )}
      {(rec.risks.length > 0 || rec.blockers.length > 0) && (
        <div className="space-y-2">
          <h3>Antes de fazer</h3>
          {rec.blockers.map((b) => <Note key={b} kind="bad">{b}</Note>)}
          {rec.risks.map((r) => <Note key={r} kind="warn">{r}</Note>)}
        </div>
      )}
      <div className="flex gap-2"><Actions tracked={tracked} /></div>
      <dl className="grid grid-cols-3 gap-3 border-t border-line pt-5">
        <Fact label="Objetivo">{rec.objective}</Fact>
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
    </div>
  );
}

const HERO_STEPS = 3;

interface Props {
  items: TrackedRecommendation[];
  art: Art;
  /** Expands the first action: it answers "what now?" without a click. */
  highlight?: boolean;
  empty: string;
}

export function RecommendationList({ items, art, highlight, empty }: Props) {
  const [openId, setOpenId] = useState<string | null>(null);
  const [closed, setClosed] = useState(false);
  const isDone = (t: TrackedRecommendation) => t.state === "done" || t.state === "dismissed";
  const active = items.filter((t) => !isDone(t));
  const done = items.filter(isDone);
  const opened = items.find((t) => t.recommendation.id === openId);
  const first = highlight ? active[0] : undefined;
  const rest = first ? active.slice(1) : active;

  const row = (t: TrackedRecommendation) => {
    const rec = t.recommendation;
    const muted = isDone(t);
    return (
      <li key={rec.id} className="border-t border-line first:border-0">
        <button type="button" onClick={() => setOpenId(rec.id)} className="group flex w-full items-center gap-4 px-5 py-3.5 text-left transition-colors hover:bg-inset/60">
          <span className={cn("shrink-0", muted && "opacity-40 grayscale")}>{art.cover(rec)}</span>
          <span className="min-w-0 flex-1">
            <span className={cn("block truncate font-medium", muted && "text-mute line-through")}>{rec.title}</span>
            <span className="block truncate text-[13px] text-mute">{[CATEGORY[rec.category], ...rec.championIds.map(art.name)].join(", ")}</span>
          </span>
          {t.state === "blocked" ? <Badge tone="bad">Bloqueada</Badge>
            : rec.priority === "critical" ? <Badge tone="bad" dot>Urgente</Badge>
            : rec.priority === "high" && <Badge tone="accent" dot>Importante</Badge>}
          <ChevronRight className="size-4 shrink-0 text-mute transition-transform group-hover:translate-x-0.5" />
        </button>
      </li>
    );
  };

  return (
    <div className="space-y-4">
      {active.length === 0 && <Empty title="Nada pendente" icon={<CircleCheck />}>{empty}</Empty>}
      {first && (
        <Card className="relative isolate overflow-hidden">
          <div aria-hidden className="mesh absolute -top-40 -right-10 -left-10 h-72" />
          <div aria-hidden className="absolute inset-0 bg-linear-to-b from-transparent via-card/80 via-45% to-card" />
          <article className="relative p-7">
            <div className="mb-14">{art.cover(first.recommendation)}</div>
            <h2 className="text-[32px] leading-10 tracking-[-0.045em]">{first.recommendation.title}</h2>
            <p className="mt-2 mb-6 max-w-[64ch] text-[15px] leading-6 text-soft">{first.recommendation.reason}</p>
            <Steps rec={first.recommendation} art={art} limit={HERO_STEPS} />
            <div className="mt-7 flex flex-wrap items-center gap-2">
              <Actions tracked={first} />
              <Button variant="ghost" onClick={() => setOpenId(first.recommendation.id)}>Ver números e fontes</Button>
            </div>
          </article>
        </Card>
      )}
      {rest.length > 0 && <Card className="overflow-hidden"><ol>{rest.map(row)}</ol></Card>}
      {done.length > 0 && (
        <div>
          <Button size="sm" variant="ghost" aria-expanded={closed} onClick={() => setClosed(!closed)}>
            {closed ? "Esconder" : "Mostrar"} feitas e dispensadas ({done.length})
          </Button>
          {closed && <Card className="mt-2 overflow-hidden"><ol>{done.map(row)}</ol></Card>}
        </div>
      )}
      <Dialog side open={opened !== undefined} onClose={() => setOpenId(null)} title={opened?.recommendation.title ?? ""}>
        {opened && <Details tracked={opened} art={art} />}
      </Dialog>
    </div>
  );
}
