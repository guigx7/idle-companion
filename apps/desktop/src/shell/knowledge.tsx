import { RefreshCw } from "lucide-react";
import { useDeferredValue, useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { cell, Empty, Fact, Loading, Meter, Note, Panel, Screen, Site, Table } from "@/components/common";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { ago, int } from "@/lib/format";
import { useAction, useKnowledge } from "@/lib/queries";
import { useUi } from "@/lib/store";

const KIND: Record<string, string> = {
  champion: "Campeões", item: "Itens", zone: "Zonas", tree: "Árvores", monster: "Monstros", system: "Sistemas", formula: "Fórmulas", rules: "Regras do Ornn",
};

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
  return (
    <Screen title="Conhecimento" lead="Regras e textos da wiki pública do jogo, guardados neste computador para consulta e cálculo."
      actions={<Button variant={info.data ? "secondary" : "primary"} disabled={running} onClick={() => { setProgress(null); sync.mutate(); }}><RefreshCw className={running ? "animate-spin" : ""} /> {running ? "Baixando" : info.data ? "Atualizar base" : "Baixar base"}</Button>}>
      {running && (
        <Panel className="mb-6 max-w-lg">
          <p className="mb-2">{progress ? `${int(progress.done)} de ${int(progress.total)} páginas` : "Lendo o índice da wiki"}</p>
          <Meter label="Progresso" value={progress?.done ?? 0} max={progress?.total ?? 1} />
          <p className="mt-2 text-[13px] text-soft">Leva cerca de um minuto, com pausas entre as páginas. A base atual continua valendo até o fim.</p>
        </Panel>
      )}
      {info.isPending ? <Loading /> : !info.data ? (
        !running && <Empty title="A base ainda não foi baixada">Sem ela o app mostra seus dados, mas não calcula equipamentos, talentos nem Ornn.</Empty>
      ) : (
        <div className="space-y-8">
          <dl className="flex gap-10"><Fact label="Versão">{info.data.version}</Fact><Fact label="Baixada">{ago(info.data.collectedAt)}</Fact></dl>
          <div>
            <input type="search" aria-label="Buscar na base" placeholder="Busque um item, zona, campeão ou sistema" value={text} onChange={(e) => setText(e.target.value)} className="h-10 w-full max-w-xl rounded-md border border-line bg-panel px-3 placeholder:text-soft" />
            {query.length >= 2 && hits.data && (
              <ul className="mt-3 max-w-3xl">
                {hits.data.length === 0 && <li className="text-soft">Nada encontrado para "{query}".</li>}
                {hits.data.map((h) => (
                  <li key={h.kind + h.id} className="border-t border-line py-2.5 first:border-0">
                    <Site url={h.url}>{h.name}</Site> <span className="text-[13px] text-soft">{KIND[h.kind] ?? h.kind}</span>
                    <p className="text-[13px] text-soft">{h.excerpt}</p>
                  </li>
                ))}
              </ul>
            )}
          </div>
          <div>
            <h2 className="mb-2">Cobertura</h2>
            <Table head={["Tipo", "Encontrados", "Lidos", "Calculáveis por inteiro", "Campos só em texto"]}>
              {Object.entries(info.data.coverage.kinds).map(([kind, c]) => c && (
                <tr key={kind}><td className={cell}>{KIND[kind] ?? kind}</td><td className={cell}>{c.found}</td><td className={cell}>{c.imported}</td><td className={cell}>{c.math}</td><td className={`${cell} text-[13px] text-soft`}>{c.missingFields.join(", ") || "—"}</td></tr>
              ))}
            </Table>
            <div className="mt-3"><Note>Itens com passiva ou ativa entram na conta só pelos atributos; o efeito é listado à parte.</Note></div>
            {info.data.coverage.errors.map((e) => <Note key={e} kind="warn">{e}</Note>)}
          </div>
        </div>
      )}
    </Screen>
  );
}
