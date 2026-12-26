import type { HuntView } from "@idle-companion/game-contracts";
import { ArrowLeft } from "lucide-react";
import { useState } from "react";
import { cell, Empty, Fact, Loaded, Meter, Note, Panel, Screen, Table } from "@/components/common";
import { RecommendationList } from "@/components/recommendations";
import { Button } from "@/components/ui/button";
import { ago, compact, dateTime, duration, int } from "@/lib/format";
import { useNow, useRecommendations, useView } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { status } from "./dashboard";
import { champion, stat, useOverview, zone } from "./labels";
import { ItemName, statLine } from "./shared";

export function Champions() {
  const chosen = useUi((s) => s.championId);
  const [detail, setDetail] = useState(chosen);
  const overview = useOverview();
  const now = useNow();
  const select = useUi((s) => s.selectChampion);
  if (detail) return <Detail id={detail} back={() => setDetail(null)} />;
  return (
    <Loaded query={overview}>
      {(data) => (
        <Screen title="Campeões" lead="Todos os campeões que o jogo já mostrou nesta conta.">
          {data.champions.length === 0 ? (
            <Empty title="Nenhum campeão lido">Abra ou recarregue o jogo com a extensão ativa.</Empty>
          ) : (
            <Table head={["Campeão", "Nível", "Estado", "Zona", "Progresso", "Poder", "Lido"]}>
              {data.champions.map((c) => (
                <tr key={c.id}>
                  <td className={cell}><button type="button" className="font-medium hover:underline" onClick={() => { select(c.id); setDetail(c.id); }}>{champion(data.names, c.id)}</button></td>
                  <td className={cell}>{c.level}</td>
                  <td className={cell}>{status(c, now).text}</td>
                  <td className={cell}>{zone(data.names, c.team?.zoneId)}</td>
                  <td className={`${cell} w-40`}>{c.team ? <div className="pt-2"><Meter label="Experiência" value={c.team.xp} max={c.team.xpToLevel} /></div> : "—"}</td>
                  <td className={cell}>{int(c.power)}</td>
                  <td className={`${cell} text-soft`}>{ago(c.seenAt, now)}</td>
                </tr>
              ))}
            </Table>
          )}
        </Screen>
      )}
    </Loaded>
  );
}

const SHEET = ["maxHp", "ad", "ap", "armor", "mr", "attackSpeed", "critChance", "critDamage", "abilityHaste", "lethality", "armorPenPct", "lifeSteal", "omnivamp", "moveSpeed"];

function Detail({ id, back }: { id: string; back: () => void }) {
  const overview = useOverview();
  const recommendations = useRecommendations();
  const hunts = useView<HuntView>("hunts");
  const go = useUi((s) => s.go);
  const now = useNow();
  return (
    <Loaded query={overview}>
      {(data) => {
        const c = data.champions.find((x) => x.id === id);
        if (!c) return <Screen title="Campeão não encontrado" actions={<Button onClick={back}>Voltar</Button>}>{null}</Screen>;
        const sessions = hunts.data?.sessions.filter((s) => s.session.actorId === id).slice(0, 12) ?? [];
        const sheet = c.stats ?? {};
        return (
          <Screen title={champion(data.names, id)}
            lead={`Nível ${c.level}. ${status(c, now).text}${c.team?.zoneId ? ` em ${zone(data.names, c.team.zoneId)}` : ""}.`}
            actions={<div className="flex gap-2"><Button variant="ghost" onClick={back}><ArrowLeft /> Todos</Button><Button onClick={() => go("builds", id)}>Abrir build</Button></div>}>
            <div className="grid gap-6 lg:grid-cols-2">
              <Panel>
                <h2 className="mb-3">Atributos</h2>
                {c.stats ? (
                  <>
                    <dl className="grid grid-cols-3 gap-3">
                      {SHEET.filter((k) => sheet[k] !== undefined || (k === "maxHp" && sheet.hp !== undefined)).map((k) => {
                        const [label, value] = stat(k, sheet[k] ?? sheet.hp);
                        return <Fact key={k} label={label}>{value}</Fact>;
                      })}
                    </dl>
                    <p className="mt-4 text-[13px] text-soft">Sem o multiplicador de tela que o jogo aplica por nível. Lidos {ago(c.statsSeenAt, now)}.</p>
                  </>
                ) : (
                  <Note>O jogo só envia a ficha do campeão em foco. Mude o foco para {champion(data.names, id)} no jogo e recarregue a página para ler.</Note>
                )}
              </Panel>
              <Panel>
                <h2 className="mb-3">Equipados</h2>
                {c.worn.length === 0 ? <p className="text-soft">Nenhum item lido.</p> : (
                  <ul className="space-y-2">{c.worn.map((i) => <li key={i.id}><ItemName item={i} /><span className="block text-[13px] text-soft">{statLine(i)}{!i.statsObserved && " (calculado pela wiki)"}</span></li>)}</ul>
                )}
              </Panel>
              <Panel>
                <h2 className="mb-3">Talentos</h2>
                {c.tree ? (
                  <dl className="grid grid-cols-3 gap-3">
                    <Fact label="Pontos livres">{int(c.freePoints)}</Fact>
                    <Fact label="Gastos">{int(c.tree.spent)}</Fact>
                    <Fact label="Total">{int(c.tree.budget)}</Fact>
                  </dl>
                ) : <Note>A árvore só é lida com o campeão em foco no jogo.</Note>}
              </Panel>
              <Panel>
                <h2 className="mb-3">Ritmo</h2>
                {c.rate ? (
                  <dl className="grid grid-cols-3 gap-3">
                    <Fact label="XP por hora">{compact(c.rate.xpPerHour)}</Fact>
                    <Fact label="Ouro por hora">{compact(c.rate.goldPerHour)}</Fact>
                    <Fact label="Próximo nível">{duration(c.hoursToLevel)}</Fact>
                  </dl>
                ) : <p className="text-soft">Ainda não há uma caçada medida nesta zona.</p>}
              </Panel>
            </div>
            <h2 className="mt-8 mb-2">Recomendações</h2>
            <RecommendationList items={(recommendations.data ?? []).filter((t) => t.recommendation.championIds.includes(id))} name={(x) => champion(data.names, x)} empty="Nada a melhorar com os dados atuais." />
            {sessions.length > 0 && (
              <>
                <h2 className="mt-8 mb-2">Últimas caçadas</h2>
                <Table head={["Início", "Zona", "Duração", "XP/h", "Ouro/h"]}>
                  {sessions.map((s) => (
                    <tr key={s.session.startedAt}>
                      <td className={cell}>{dateTime(s.session.startedAt)}</td><td className={cell}>{zone(data.names, s.session.placeId)}</td>
                      <td className={cell}>{duration(s.hours)}</td><td className={cell}>{int(s.xpPerHour)}</td><td className={cell}>{int(s.goldPerHour)}</td>
                    </tr>
                  ))}
                </Table>
              </>
            )}
          </Screen>
        );
      }}
    </Loaded>
  );
}
