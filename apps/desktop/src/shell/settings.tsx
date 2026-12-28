import type { Overview, Profile } from "@idle-companion/game-contracts";
import { useQuery } from "@tanstack/react-query";
import { Monitor, Moon, Sun } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Card, Screen } from "@/components/common";
import { EntityPicture } from "./knowledge";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Segmented } from "@/components/ui/segmented";
import { Select } from "@/components/ui/select";
import { api } from "@/lib/api";
import { ago, dateTime } from "@/lib/format";
import { useAction, useGames, useGoals, useProfile, useProfiles, useRequest, useView } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { type Theme, useTheme } from "@/lib/theme";

const THEMES: [Theme, ReactNode][] = [["system", <><Monitor /> Sistema</>], ["light", <><Sun /> Claro</>], ["dark", <><Moon /> Escuro</>]];

function Setting({ title, text, children }: { title: string; text: string; children: ReactNode }) {
  return (
    <Card>
      <div className="p-6"><h2>{title}</h2><p className="mt-0.5 mb-5 max-w-[68ch] text-soft">{text}</p>{children}</div>
    </Card>
  );
}

export function Settings() {
  const profiles = useProfiles().data ?? [];
  const games = useGames().data ?? [];
  const current = useProfile();
  const selectProfile = useUi((s) => s.selectProfile);
  const { theme, setTheme } = useTheme();
  const [deleting, setDeleting] = useState<Profile | null>(null);
  const save = useAction(api.saveExport, (path) => `Exportado para ${path}`);
  const remove = useRequest<"deleteProfile">("Perfil excluído deste computador.");
  const logs = useQuery({ queryKey: ["logs"], queryFn: () => api.ask({ command: "logs" }) });
  return (
    <Screen title="Configurações">
      <div className="space-y-6">
        <Setting title="Aparência" text="Sistema acompanha o tema do computador.">
          <Segmented label="Tema" value={theme} onChange={setTheme} options={THEMES} />
        </Setting>
        <Notifications />
        {current && <Priorities />}
        <Setting title="Perfis" text="Cada conta do jogo tem dados, histórico e recomendações separados.">
          {profiles.length === 0 ? <p className="text-mute">Nenhum perfil ainda. Conecte o jogo ou importe um arquivo em Conexão.</p> : (
            <ul className="divide-y divide-line rounded-lg border border-line">
              {profiles.map((p) => (
                <li key={p.id} className="flex items-center gap-3 px-4 py-3">
                  <div className="min-w-0 flex-1">
                    <span className="font-medium">{p.displayName}</span> {p.id === current?.id && <Badge className="ml-1">Aberto</Badge>}
                    <span className="block text-[13px] text-mute">{games.find((g) => g.descriptor.id === p.gameId)?.descriptor.name ?? p.gameId}, dados de {ago(p.lastSeenAt)}</span>
                  </div>
                  {!p.isDemo && <Button size="sm" onClick={() => save.mutate(p.id)}>Exportar</Button>}
                  <Button size="sm" variant="ghost" className="hover:text-bad" onClick={() => setDeleting(p)}>Excluir</Button>
                </li>
              ))}
            </ul>
          )}
        </Setting>
        <Retention />
        <Setting title="Registro" text="Avisos e erros recentes, úteis para pedir suporte.">
          {!logs.data?.length ? <p className="text-mute">Nenhum aviso ou erro registrado.</p> : (
            <ul className="scroll-thin max-h-72 overflow-y-auto rounded-lg border border-line">
              {logs.data.slice(0, 50).map((l, i) => (
                <li key={i} className="flex gap-4 border-t border-line px-4 py-2.5 text-[13px] first:border-0">
                  <span className="shrink-0 font-mono text-[12px] text-mute">{dateTime(l.at)}</span><span className="break-words text-soft">{l.message}</span>
                </li>
              ))}
            </ul>
          )}
        </Setting>
      </div>
      <Dialog open={deleting !== null} onClose={() => setDeleting(null)} title={`Excluir ${deleting?.displayName}?`}>
        <p className="mb-6 text-soft">Apaga deste computador os dados lidos, o histórico de caçadas e as recomendações deste perfil. Sua conta no jogo não muda. Não dá para desfazer.</p>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setDeleting(null)}>Cancelar</Button>
          <Button variant="danger" onClick={() => { remove.mutate({ command: "deleteProfile", profileId: deleting!.id }); selectProfile(null); setDeleting(null); }}>Excluir perfil</Button>
        </div>
      </Dialog>
    </Screen>
  );
}

/** Per-character goals. Works for any game whose overview lists characters. */
function Priorities() {
  const { goals, update } = useGoals();
  const profile = useProfile();
  const overview = useView<Overview>("overview").data;
  const objectives = useGames().data?.find((g) => g.descriptor.id === profile?.gameId)?.descriptor.objectives ?? [];
  if (!goals || !overview?.champions?.length) return null;
  const toggle = (id: string) =>
    update({ priorityActors: goals.priorityActors.includes(id) ? goals.priorityActors.filter((x) => x !== id) : [...goals.priorityActors, id] });
  return (
    <Setting title="Prioridade dos campeões" text="Os marcados recebem itens primeiro e entram nas contas mesmo fora do time.">
      <ul className="scroll-thin max-h-96 divide-y divide-line overflow-y-auto rounded-lg border border-line">
        {overview.champions.map((c) => (
          <li key={c.id} className="flex items-center justify-between gap-4 px-4 py-2">
            <label className="flex flex-1 items-center gap-3">
              <input type="checkbox" className="size-4 accent-ink" checked={goals.priorityActors.includes(c.id)} onChange={() => toggle(c.id)} />
              <EntityPicture kind="champion" id={c.id} size={32} />
              <span><span className="font-medium">{overview.names.champions[c.id] ?? c.id}</span><span className="block text-[13px] text-mute">Nível {c.level}</span></span>
            </label>
            <Select label={`Objetivo de ${c.id}`} className="w-52" value={goals.actorObjectives[c.id] ?? ""} options={[["", "Igual ao da conta"], ...objectives]} onChange={(o) => update({ actorObjectives: { ...goals.actorObjectives, [c.id]: o } })} />
          </li>
        ))}
      </ul>
    </Setting>
  );
}

const NOTIFICATIONS = "notifications";

function Notifications() {
  const value = useQuery({ queryKey: ["preference", NOTIFICATIONS], queryFn: () => api.ask({ command: "preference", key: NOTIFICATIONS }) });
  const save = useRequest<"setPreference">();
  return (
    <Setting title="Avisos" text="Com a janela fechada, o app continua na barra de menu e avisa quando algo importante acontece: campeão parado, mochila cheia, item melhor.">
      <Segmented label="Avisos" value={value.data ?? "on"} onChange={(v) => save.mutate({ command: "setPreference", key: NOTIFICATIONS, value: v })} options={[["on", "Ligados"], ["off", "Desligados"]]} />
    </Setting>
  );
}

const RETENTION = "sessionRetentionDays";

function Retention() {
  const value = useQuery({ queryKey: ["preference", RETENTION], queryFn: () => api.ask({ command: "preference", key: RETENTION }) });
  const save = useRequest<"setPreference">("Limite de histórico salvo.");
  return (
    <Setting title="Histórico de caçadas" text="Sessões mais antigas que o limite são apagadas deste computador na hora.">
      <Select label="Guardar histórico por" className="w-52" value={value.data ?? "0"} onChange={(days) => save.mutate({ command: "setPreference", key: RETENTION, value: days })}
        options={[["0", "Sem limite"], ["30", "30 dias"], ["90", "90 dias"], ["365", "1 ano"]]} />
    </Setting>
  );
}
