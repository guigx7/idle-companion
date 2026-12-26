import { FolderOpen, Play, Plug, Upload } from "lucide-react";
import { useRef } from "react";
import { cell, Fact, Loaded, Note, Panel, Screen, Site, Table } from "@/components/common";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { ago, dateTime } from "@/lib/format";
import { useAction, useBridge, useCoverage, useGames, useNow, useProfile } from "@/lib/queries";
import { useQuery } from "@tanstack/react-query";
import { useUi } from "@/lib/store";

export const SOURCE: Record<string, string> = { live: "Extensão", import: "Arquivo", manual: "Digitado", demo: "Demonstração" };

export function Connection() {
  const profile = useProfile();
  const { gameId, selectProfile, go, notify } = useUi();
  const game = useGames().data?.find((g) => g.descriptor.id === gameId);
  const bridge = useBridge();
  const coverage = useCoverage();
  const now = useNow();
  const file = useRef<HTMLInputElement>(null);
  const install = useAction(api.bridgeInstall, "Ponte instalada.");
  const uninstall = useAction(api.bridgeUninstall, "Ponte removida.");
  const reveal = useAction(api.revealExtension);
  const load = useAction(async (f: File) => {
    const id = await api.ask({ command: "import", text: await f.text() });
    selectProfile(id);
  }, "Arquivo importado.");
  const demo = useAction(async () => {
    if (!gameId) return;
    selectProfile(await api.ask({ command: "startDemo", gameId }));
    go("dashboard");
  });
  const events = useQuery({
    queryKey: ["player", profile?.id, "events"],
    queryFn: () => api.ask({ command: "events", profileId: profile!.id }),
    enabled: profile !== undefined,
  });
  const ready = (bridge.data?.installed.length ?? 0) > 0;

  return (
    <Screen title="Conexão" lead={`O Idle Companion só lê o que ${game?.descriptor.name ?? "o jogo"} já mostra a você. Não clica, não envia comandos, não pede senha e guarda tudo neste computador.`}>
      <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
        <Panel>
          <h2 className="mb-4">Ler o jogo ao vivo</h2>
          <ol className="space-y-5">
            <Step n={1} title="Instale a ponte" text="Registra um pequeno programa que só a extensão do Idle Companion pode abrir. Nenhuma porta de rede é usada.">
              <Button variant={ready ? "secondary" : "primary"} disabled={install.isPending} onClick={() => install.mutate()}><Plug /> {ready ? "Reinstalar ponte" : "Instalar ponte"}</Button>
              {ready && <Button variant="ghost" onClick={() => uninstall.mutate()}>Remover</Button>}
              {bridge.isError && <Note kind="bad">{String(bridge.error)}</Note>}
              {ready && <span className="text-good">Instalada em {bridge.data!.installed.join(", ")}</span>}
              {bridge.data?.browsers.length === 0 && <Note kind="warn">Nenhum navegador compatível encontrado (Chrome, Edge, Brave ou Chromium).</Note>}
            </Step>
            <Step n={2} title="Carregue a extensão" text="Em chrome://extensions, ligue o Modo do desenvolvedor, clique em Carregar sem compactação e escolha a pasta que o botão abre.">
              <Button disabled={reveal.isPending} onClick={() => reveal.mutate()}><FolderOpen /> Abrir pasta da extensão</Button>
              {reveal.data && <code className="text-[13px] break-all text-soft">{reveal.data}</code>}
            </Step>
            <Step n={3} title="Abra ou recarregue o jogo" text="Os dados chegam em alguns segundos. Para ler a ficha e a árvore de cada campeão, coloque-o em foco e recarregue.">
              {game && <Site url={game.descriptor.website}>Abrir {game.descriptor.name}</Site>}
            </Step>
          </ol>
        </Panel>
        <div className="space-y-6">
          <Panel>
            <h2 className="mb-1">Sem conectar</h2>
            <p className="mb-4 text-soft">Importe um arquivo exportado pelo app ou veja uma conta inventada.</p>
            <div className="flex flex-wrap gap-2">
              <input ref={file} type="file" accept="application/json,.json" aria-label="Arquivo para importar" className="hidden"
                onChange={(e) => { const f = e.target.files?.[0]; if (f) load.mutate(f); e.target.value = ""; }} />
              <Button onClick={() => file.current?.click()}><Upload /> Importar arquivo</Button>
              <Button disabled={demo.isPending} onClick={() => demo.mutate()}><Play /> Ver demonstração</Button>
            </div>
          </Panel>
          {profile && (
            <Panel>
              <h2 className="mb-3">Perfil atual</h2>
              <dl className="grid grid-cols-2 gap-3">
                <Fact label="Nome">{profile.displayName}</Fact>
                <Fact label="Último dado">{ago(profile.lastSeenAt, now)}</Fact>
              </dl>
              <Button size="sm" className="mt-4" onClick={() => { void navigator.clipboard.writeText(JSON.stringify(coverage.data ?? [], null, 2)); notify("Cobertura copiada."); }}>Copiar cobertura para suporte</Button>
            </Panel>
          )}
        </div>
      </div>
      {profile && (
        <>
          <h2 className="mt-10 mb-2">O que já foi lido</h2>
          <Loaded query={coverage}>
            {(fields) => (
              <Table head={["Grupo", "Dado", "Lido", "Origem", "Como completar"]}>
                {fields.map((f) => (
                  <tr key={f.group + f.field}>
                    <td className={`${cell} text-soft`}>{f.group}</td><td className={cell}>{f.field}</td>
                    <td className={cell}>{f.available ? ago(f.observedAt, now) : <span className="text-warn">Falta</span>}</td>
                    <td className={cell}>{f.source ? SOURCE[f.source] : "—"}</td><td className={`${cell} text-soft`}>{f.hint}</td>
                  </tr>
                ))}
              </Table>
            )}
          </Loaded>
          {events.data && events.data.length > 0 && (
            <>
              <h2 className="mt-10 mb-2">Últimos recebimentos</h2>
              <Table head={["Recebido", "Origem", "Partes", "Avisos"]}>
                {events.data.slice(0, 15).map((e) => (
                  <tr key={`${e.receivedAt}:${e.capturedAt}`}>
                    <td className={cell}>{dateTime(e.receivedAt)}</td><td className={cell}>{SOURCE[e.source]}</td>
                    <td className={`${cell} text-soft`}>{e.sections.join(", ")}</td><td className={cell}>{e.warnings.join("; ") || "—"}</td>
                  </tr>
                ))}
              </Table>
            </>
          )}
        </>
      )}
    </Screen>
  );
}

function Step({ n, title, text, children }: { n: number; title: string; text: string; children?: React.ReactNode }) {
  return (
    <li className="flex gap-4">
      <span className="grid size-7 shrink-0 place-items-center rounded-full bg-raised font-semibold">{n}</span>
      <div><h3>{title}</h3><p className="mt-0.5 max-w-[60ch] text-soft">{text}</p><div className="mt-2.5 flex flex-wrap items-center gap-3">{children}</div></div>
    </li>
  );
}
