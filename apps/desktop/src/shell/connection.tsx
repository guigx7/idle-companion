import { useQuery } from "@tanstack/react-query";
import { Check, Copy, FolderOpen, Play, Upload } from "lucide-react";
import { type ReactNode, useRef } from "react";
import { Card, cell, Loaded, Note, Panel, Screen, Site, Table } from "@/components/common";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { api } from "@/lib/api";
import { cn } from "@/lib/cn";
import { ago, dateTime } from "@/lib/format";
import { useAction, useBridge, useCoverage, useGames, useNow, useProfile } from "@/lib/queries";
import { useUi } from "@/lib/store";

const SOURCE: Record<string, string> = { live: "Extensão", import: "Arquivo", manual: "Digitado", demo: "Demonstração" };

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
  const received = profile !== undefined && !profile.isDemo;

  return (
    <Screen title="Conexão" lead={`O Idle Companion só lê o que ${game?.descriptor.name ?? "o jogo"} já mostra a você. Não clica, não envia comandos, não pede senha e guarda tudo neste computador.`}
      actions={
        <>
          <input ref={file} type="file" accept="application/json,.json" aria-label="Arquivo para importar" className="hidden"
            onChange={(e) => { const f = e.target.files?.[0]; if (f) load.mutate(f); e.target.value = ""; }} />
          <Button onClick={() => file.current?.click()}><Upload /> Importar arquivo</Button>
          <Button disabled={demo.isPending} onClick={() => demo.mutate()}><Play /> Ver demonstração</Button>
        </>
      }>
      <Card>
        <ol>
          <Step n={1} done={ready} title="Instale a ponte" text="Registra um pequeno programa que só a extensão do Idle Companion pode abrir. Nenhuma porta de rede é usada.">
            <Button variant={ready ? "secondary" : "primary"} disabled={install.isPending} onClick={() => install.mutate()}>{ready ? "Reinstalar ponte" : "Instalar ponte"}</Button>
            {ready && <Button variant="ghost" onClick={() => uninstall.mutate()}>Remover</Button>}
            {ready && <span className="text-[13px] text-mute">Instalada em {bridge.data!.installed.join(", ")}</span>}
            {bridge.isError && <Note kind="bad">{String(bridge.error)}</Note>}
            {bridge.data?.browsers.length === 0 && <Note kind="warn">Nenhum navegador compatível encontrado (Chrome, Edge, Brave ou Chromium).</Note>}
          </Step>
          <Step n={2} done={received} title="Carregue a extensão" text="Em chrome://extensions, ligue o Modo do desenvolvedor e arraste a pasta para a página.">
            <Button disabled={reveal.isPending} onClick={() => reveal.mutate()}><FolderOpen /> Abrir pasta da extensão</Button>
            {reveal.data && <code className="font-mono text-[12px] break-all text-mute">{reveal.data}</code>}
          </Step>
          <Step n={3} done={received} title="Abra o jogo e aperte I" text="Os dados do time chegam em segundos. Ao abrir a mochila uma vez, o app lê também baú, materiais, itens e talentos de todo o time.">
            {game && <Site url={game.descriptor.website}>Abrir {game.descriptor.name}</Site>}
          </Step>
        </ol>
      </Card>
      {profile && (
        <div className="mt-10 space-y-6">
          <div className="flex items-end justify-between gap-4">
            <h2 className="text-[20px] leading-7 tracking-[-0.03em]">O que já foi lido</h2>
            <Button size="sm" variant="ghost" onClick={() => { void navigator.clipboard.writeText(JSON.stringify(coverage.data ?? [], null, 2)); notify("Cobertura copiada."); }}><Copy /> Copiar para suporte</Button>
          </div>
          <Loaded query={coverage}>
            {(fields) => (
              <Table head={["Dado", "Situação", "Origem", "Como atualizar"]}>
                {fields.map((f) => (
                  <tr key={f.group + f.field}>
                    <td className={cell}><span className="font-medium">{f.field}</span><span className="block text-[13px] text-mute">{f.group}</span></td>
                    <td className={cell}>{f.available ? <Badge tone="good" dot>{ago(f.observedAt, now)}</Badge> : <Badge tone="warn" dot>Falta</Badge>}</td>
                    <td className={cell}>{f.source ? SOURCE[f.source] : "—"}</td>
                    <td className={cn(cell, "text-[13px] text-soft")}>{f.hint}</td>
                  </tr>
                ))}
              </Table>
            )}
          </Loaded>
          {events.data && events.data.length > 0 && (
            <Panel title="Últimos recebimentos" className="p-0">
              <ul className="scroll-thin max-h-72 overflow-y-auto">
                {events.data.slice(0, 20).map((e) => (
                  <li key={`${e.receivedAt}:${e.capturedAt}`} className="flex gap-5 border-t border-line px-5 py-2.5 text-[13px] first:border-0">
                    <span className="shrink-0 font-mono text-[12px] text-mute">{dateTime(e.receivedAt)}</span>
                    <span className="text-soft">{e.sections.join(", ")}{e.warnings.length > 0 && <span className="text-warn"> ({e.warnings.join("; ")})</span>}</span>
                  </li>
                ))}
              </ul>
            </Panel>
          )}
        </div>
      )}
    </Screen>
  );
}

function Step({ n, done, title, text, children }: { n: number; done: boolean; title: string; text: string; children?: ReactNode }) {
  return (
    <li className="flex gap-4 border-t border-line p-6 first:border-0">
      <span className={cn("grid size-7 shrink-0 place-items-center rounded-full text-[13px] font-medium", done ? "bg-ink text-(--base)" : "border border-line-strong text-soft")}>
        {done ? <Check className="size-4" aria-label="feito" /> : n}
      </span>
      <div>
        <h2>{title}</h2>
        <p className="mt-0.5 max-w-[64ch] text-soft">{text}</p>
        <div className="mt-4 flex flex-wrap items-center gap-3">{children}</div>
      </div>
    </li>
  );
}
