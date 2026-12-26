import { useQuery } from "@tanstack/react-query";
import { BookOpen, FileText, RefreshCw, Search } from "lucide-react";
import { useDeferredValue, useEffect, useState } from "react";
import { Card, cell, Empty, field, Loading, Meter, Note, Screen, Site, Stats, Table } from "@/components/common";
import { Picture } from "@/components/picture";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { cn } from "@/lib/cn";
import { ago, int } from "@/lib/format";
import { useAction, useKnowledge } from "@/lib/queries";
import { useUi } from "@/lib/store";

export const KIND: Record<string, string> = {
  champion: "Campeões", item: "Itens", zone: "Zonas", tree: "Árvores", monster: "Monstros", system: "Sistemas", formula: "Fórmulas", rules: "Regras do Ornn",
};

/** Picture of a knowledge entry, when its kind has one. */
export function EntityPicture({ kind, id, size }: { kind: string; id: string; size: number }) {
  const fallback = <FileText className="size-4 text-mute" />;
  if (!["champion", "item", "zone", "tree"].includes(kind)) return fallback;
  return <Picture src={`${kind === "tree" ? "champion" : kind}/${id}`} size={size} className="rounded object-cover" fallback={fallback} />;
}

export function Knowledge() {
  const gameId = useUi((s) => s.gameId) ?? "";
  const info = useKnowledge();
  const [text, setText] = useState("");
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const sync = useAction(() => api.syncKnowledge(gameId), "Base atualizada.");
  const query = useDeferredValue(text.trim());
  const hits = useQuery({
    queryKey: ["knowledge", gameId, "search", query],
    queryFn: () => api.ask({ command: "searchKnowledge", gameId, query }),
    enabled: query.length >= 2,
  });
  useEffect(() => api.on<{ done: number; total: number }>("knowledge-progress", setProgress), []);
  const running = sync.isPending;
  const kinds = Object.entries(info.data?.coverage.kinds ?? {});
  return (
    <Screen title="Conhecimento" lead="Regras e textos da wiki pública do jogo, guardados neste computador para consulta e cálculo."
      actions={<Button variant={info.data ? "secondary" : "primary"} disabled={running} onClick={() => { setProgress(null); sync.mutate(); }}><RefreshCw className={running ? "animate-spin" : ""} /> {running ? "Baixando" : info.data ? "Atualizar base" : "Baixar base"}</Button>}>
      {running && (
        <Card className="mb-6 p-5">
          <p className="mb-3 font-medium">{progress ? `${int(progress.done)} de ${int(progress.total)} páginas` : "Lendo o índice da wiki"}</p>
          <Meter label="Progresso" value={progress?.done ?? 0} max={progress?.total ?? 1} />
          <p className="mt-3 text-[13px] text-mute">Leva cerca de um minuto, com pausas entre as páginas. A base atual continua valendo até o fim.</p>
        </Card>
      )}
      {info.isPending ? <Loading /> : !info.data ? (
        !running && <Empty title="A base ainda não foi baixada" icon={<BookOpen />}>Sem ela o app mostra seus dados, mas não calcula equipamentos, talentos nem Ornn.</Empty>
      ) : (
        <div className="space-y-6">
          <label className={cn(field, "h-12 gap-3 px-4")}>
            <Search className="size-4 text-mute" />
            <input type="search" aria-label="Buscar na base" placeholder="Busque um item, zona, campeão ou sistema" value={text} onChange={(e) => setText(e.target.value)} className="w-full bg-transparent text-[15px] outline-none placeholder:text-mute" />
          </label>
          {query.length >= 2 && hits.data ? (
            hits.data.length === 0 ? <Empty title={`Nada encontrado para "${query}"`}>Tente outra palavra ou uma parte do nome.</Empty> : (
              <Card className="overflow-hidden">
                <ul>
                  {hits.data.map((h) => (
                    <li key={h.kind + h.id} className="flex items-start gap-4 border-t border-line px-5 py-4 first:border-0">
                      <span className="grid size-10 shrink-0 place-items-center overflow-hidden rounded-md bg-inset"><EntityPicture kind={h.kind} id={h.id} size={32} /></span>
                      <div className="min-w-0">
                        <Site url={h.url}>{h.name}</Site> <span className="ml-1 text-[13px] text-mute">{KIND[h.kind] ?? h.kind}</span>
                        <p className="mt-0.5 line-clamp-2 text-[13px] text-soft">{h.excerpt}</p>
                      </div>
                    </li>
                  ))}
                </ul>
              </Card>
            )
          ) : (
            <>
              <Stats items={[
                { label: "Última atualização", value: ago(info.data.collectedAt) },
                ...["item", "zone", "champion"].flatMap((k) => { const c = info.data!.coverage.kinds[k]; return c ? [{ label: KIND[k]!, value: int(c.imported) }] : []; }),
              ]} />
              <Table head={["Tipo", "Encontrados", "Lidos", "Calculáveis por inteiro", "Campos só em texto"]}>
                {kinds.map(([kind, c]) => c && (
                  <tr key={kind}><td className={cn(cell, "font-medium")}>{KIND[kind] ?? kind}</td><td className={cell}>{c.found}</td><td className={cell}>{c.imported}</td><td className={cell}>{c.math}</td><td className={cn(cell, "text-[13px] text-mute")}>{c.missingFields.join(", ") || "—"}</td></tr>
                ))}
              </Table>
              <Note>Itens com passiva ou ativa entram na conta só pelos atributos; o efeito é listado à parte. Versão da base: <span className="font-mono text-[12px]">{info.data.version}</span></Note>
              {info.data.coverage.errors.map((e) => <Note key={e} kind="warn">{e}</Note>)}
            </>
          )}
        </div>
      )}
    </Screen>
  );
}
