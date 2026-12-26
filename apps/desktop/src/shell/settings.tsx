import type { Overview, Profile } from "@idle-companion/game-contracts";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { cell, Panel, Screen, Table } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Select } from "@/components/ui/select";
import { api } from "@/lib/api";
import { ago, dateTime } from "@/lib/format";
import { useAction, useGames, useGoals, useProfile, useProfiles, useRequest, useView } from "@/lib/queries";
import { useUi } from "@/lib/store";

export function Settings() {
  const profiles = useProfiles().data ?? [];
  const games = useGames().data ?? [];
  const current = useProfile();
  const selectProfile = useUi((s) => s.selectProfile);
  const [deleting, setDeleting] = useState<Profile | null>(null);
  const save = useAction(api.saveExport, (path) => `Exportado para ${path}`);
  const remove = useRequest<"deleteProfile">("Perfil excluído deste computador.");
  const logs = useQuery({ queryKey: ["logs"], queryFn: () => api.ask({ command: "logs" }) });
  return (
    <Screen title="Configurações">
      <div className="space-y-10">
        <section>
          <h2 className="mb-2">Perfis</h2>
          {profiles.length === 0 ? <p className="text-soft">Nenhum perfil ainda. Conecte o jogo ou importe um arquivo em Conexão.</p> : (
            <Table head={["Perfil", "Jogo", "Último dado", ""]}>
              {profiles.map((p) => (
                <tr key={p.id}>
                  <td className={cell}>{p.displayName}{p.id === current?.id && <span className="text-soft"> (aberto)</span>}</td>
                  <td className={cell}>{games.find((g) => g.descriptor.id === p.gameId)?.descriptor.name ?? p.gameId}</td>
                  <td className={cell}>{ago(p.lastSeenAt)}</td>
                  <td className={`${cell} flex justify-end gap-2`}>
                    {!p.isDemo && <Button size="sm" onClick={() => save.mutate(p.id)}>Exportar</Button>}
                    <Button size="sm" variant="danger" onClick={() => setDeleting(p)}>Excluir</Button>
                  </td>
                </tr>
              ))}
            </Table>
          )}
        </section>
        {current && <Priorities />}
        <Retention />
        <section>
          <h2 className="mb-2">Registro</h2>
          {!logs.data?.length ? <p className="text-soft">Nenhum aviso ou erro registrado.</p> : (
            <Table head={["Quando", "Área", "Mensagem"]}>
              {logs.data.slice(0, 50).map((l, i) => <tr key={i}><td className={cell}>{dateTime(l.at)}</td><td className={cell}>{l.scope}</td><td className={`${cell} break-words text-soft`}>{l.message}</td></tr>)}
            </Table>
          )}
        </section>
      </div>
      <Dialog open={deleting !== null} onClose={() => setDeleting(null)} title={`Excluir ${deleting?.displayName}?`}>
        <p className="mb-5 text-soft">Apaga deste computador os dados lidos, o histórico de caçadas e as recomendações deste perfil. Sua conta no jogo não muda. Não dá para desfazer.</p>
        <div className="flex gap-2">
          <Button variant="danger" onClick={() => { remove.mutate({ command: "deleteProfile", profileId: deleting!.id }); selectProfile(null); setDeleting(null); }}>Excluir perfil</Button>
          <Button variant="ghost" onClick={() => setDeleting(null)}>Cancelar</Button>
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
    <section>
      <h2 className="mb-1">Prioridade dos campeões</h2>
      <p className="mb-3 text-soft">Os marcados recebem itens primeiro e entram nas contas mesmo fora do time.</p>
      <Panel className="scroll-thin max-h-96 overflow-y-auto">
        <ul className="space-y-2">
          {overview.champions.map((c) => (
            <li key={c.id} className="flex items-center justify-between gap-4">
              <label className="flex items-center gap-3"><input type="checkbox" className="size-4 accent-brass" checked={goals.priorityActors.includes(c.id)} onChange={() => toggle(c.id)} />{overview.names.champions[c.id] ?? c.id}<span className="text-soft">nível {c.level}</span></label>
              <Select label={`Objetivo de ${c.id}`} className="w-52" value={goals.actorObjectives[c.id] ?? ""} options={[["", "Igual ao da conta"], ...objectives]} onChange={(o) => update({ actorObjectives: { ...goals.actorObjectives, [c.id]: o } })} />
            </li>
          ))}
        </ul>
      </Panel>
    </section>
  );
}

const RETENTION = "sessionRetentionDays";

function Retention() {
  const value = useQuery({ queryKey: ["preference", RETENTION], queryFn: () => api.ask({ command: "preference", key: RETENTION }) });
  const save = useRequest<"setPreference">("Limite de histórico salvo.");
  return (
    <section>
      <h2 className="mb-1">Histórico de caçadas</h2>
      <p className="mb-3 text-soft">Sessões mais antigas que o limite são apagadas deste computador na hora.</p>
      <Select label="Guardar histórico por" className="w-52" value={value.data ?? "0"} onChange={(days) => save.mutate({ command: "setPreference", key: RETENTION, value: days })}
        options={[["0", "Sem limite"], ["30", "30 dias"], ["90", "90 dias"], ["365", "1 ano"]]} />
    </section>
  );
}
