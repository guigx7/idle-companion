import type { ChampionSummary, HuntView, Item, Names, Outlook } from "@idle-companion/game-contracts";
import { ArrowLeft, ArrowRightLeft, Pin, Users } from "lucide-react";
import { useState } from "react";
import { cell, Empty, Loaded, Note, Panel, Screen, Stats, Table } from "@/components/common";
import { RecommendationList } from "@/components/recommendations";
import { Picture } from "@/components/picture";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ago, compact, dateTime, duration, int } from "@/lib/format";
import { useNow, useRecommendations, useView } from "@/lib/queries";
import { useUi } from "@/lib/store";
import { status, TeamCard } from "./dashboard";
import { champion, itemLabel, stat, useOverview, zone } from "./labels";
import { ItemTile, ItemTip, LevelRing, Portrait, StatIcon, useArt, ZoneArt } from "./shared";

export function Champions() {
  const { championId, selectChampion } = useUi();
  const [detail, setDetail] = useState(championId);
  const overview = useOverview();
  if (detail) return <Detail id={detail} back={() => { setDetail(null); selectChampion(null); }} />;
  return (
    <Loaded query={overview}>
      {(data) => {
        const open = (c: ChampionSummary) => { selectChampion(c.id); setDetail(c.id); };
        const team = data.champions.filter((c) => c.team);
        const bench = data.champions.filter((c) => !c.team);
        return (
          <Screen title="Campeões" lead="Todos os campeões que o jogo já mostrou nesta conta.">
            {data.champions.length === 0 && <Empty title="Nenhum campeão lido" icon={<Users />}>Abra ou recarregue o jogo com a extensão ativa.</Empty>}
            {team.length > 0 && (
              <div className="grid grid-cols-[repeat(auto-fill,minmax(320px,1fr))] gap-4">
                {team.map((c) => <TeamCard key={c.id} c={c} data={data} onOpen={() => open(c)} />)}
              </div>
            )}
            {bench.length > 0 && (
              <>
                <h2 className="mt-10 mb-4 text-[20px] leading-7 tracking-[-0.03em]">Fora do time</h2>
                <ul className="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-3">
                  {bench.map((c) => (
                    <li key={c.id}>
                      <button type="button" onClick={() => open(c)} className="flex w-full items-center gap-3 rounded-xl border border-line bg-card p-3 text-left shadow-card transition-colors hover:border-line-strong">
                        <Portrait id={c.id} className={c.level > 1 ? "" : "opacity-60 grayscale"} />
                        <span className="min-w-0"><span className="block truncate font-medium">{champion(data.names, c.id)}</span><span className="block text-[13px] text-mute">Nível {c.level}</span></span>
                      </button>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </Screen>
        );
      }}
    </Loaded>
  );
}

const SHEET = ["maxHp", "ad", "ap", "armor", "mr", "attackSpeed", "critChance", "critDamage", "abilityHaste", "lethality", "armorPenPct", "lifeSteal", "omnivamp", "moveSpeed"];
const SLOTS = 6;

/** Which items deserve investment and which are only keeping the seat warm. */
function Verdicts({ c }: { c: ChampionSummary }) {
  const judged = c.worn.flatMap((item) => (c.outlooks[item.id] ? [{ item, outlook: c.outlooks[item.id]! }] : []));
  const group = (lasts: boolean, title: string, icon: React.ReactNode) => {
    const list = judged.filter((j) => j.outlook.lasts === lasts);
    return list.length > 0 && (
      <div>
        <h3 className="mb-2 flex items-center gap-2 [&_svg]:size-4">{icon}{title}</h3>
        <ul className="space-y-1.5">
          {list.map(({ item, outlook }: { item: Item; outlook: Outlook }) => (
            <li key={item.id} className="grid grid-cols-[minmax(0,1fr)_minmax(0,1.3fr)] gap-4"><span className="truncate" title={itemLabel(item)}>{itemLabel(item)}</span><span className="text-[13px] text-mute">{outlook.reason}</span></li>
          ))}
        </ul>
      </div>
    );
  };
  return <div className="mt-6 space-y-5 border-t border-line pt-5">{group(true, "Vão ficar", <Pin className="text-good" />)}{group(false, "Vão ser trocados", <ArrowRightLeft className="text-mute" />)}</div>;
}

/** The next pieces of the build that can already drop. */
function Chase({ c, names }: { c: ChampionSummary; names: Names }) {
  if (c.chase.length === 0) return null;
  return (
    <Panel title="Próximos itens da build" className="p-0">
      <ul>
        {c.chase.map((t) => (
          <li key={t.id} className="flex items-center gap-4 border-t border-line px-5 py-3.5 first:border-0">
            <span className="grid size-12 shrink-0 place-items-center overflow-hidden rounded-lg bg-inset"><Picture src={`item/${t.id}`} size={48} /></span>
            <span className="min-w-0 flex-1"><span className="block font-medium">{t.name}</span><span className="block text-[13px] text-mute">Cai em {t.zones.map((z) => zone(names, z)).join(", ")}</span></span>
            {t.owned && <Badge>Você tem letra {t.owned.quality}</Badge>}
          </li>
        ))}
      </ul>
    </Panel>
  );
}

/** Six pieces of gear plus the boots, always in the same place, like the game's own doll. */
function Doll({ worn }: { worn: Item[] }) {
  const gear = worn.filter((i) => i.tier !== "boots");
  const slots: (Item | undefined)[] = [...Array.from({ length: Math.max(SLOTS, gear.length) }, (_, i) => gear[i]), worn.find((i) => i.tier === "boots")];
  return (
    <ul className="grid grid-cols-[repeat(auto-fill,64px)] gap-4">
      {slots.map((item, i) => (
        <li key={item?.id ?? `empty${i}`}>
          {item ? <ItemTip item={item} note={item.statsObserved ? undefined : "Atributos calculados pela wiki"}><button type="button" aria-label={itemLabel(item)} className="block rounded-lg"><ItemTile item={item} size="lg" /></button></ItemTip> : <ItemTile item={undefined} size="lg" />}
        </li>
      ))}
    </ul>
  );
}

function Detail({ id, back }: { id: string; back: () => void }) {
  const overview = useOverview();
  const recommendations = useRecommendations();
  const hunts = useView<HuntView>("hunts");
  const art = useArt();
  const go = useUi((s) => s.go);
  const now = useNow();
  return (
    <Loaded query={overview}>
      {(data) => {
        const c = data.champions.find((x) => x.id === id);
        if (!c) return <Screen title="Campeão não encontrado" actions={<Button onClick={back}>Voltar</Button>}>{null}</Screen>;
        const name = champion(data.names, id);
        const sessions = hunts.data?.sessions.filter((s) => s.session.actorId === id).slice(0, 12) ?? [];
        const sheet = c.stats ?? {};
        const { text, tone } = status(c, now);
        return (
          <div className="relative">
            {c.team?.zoneId && (
              <div aria-hidden className="absolute inset-x-0 top-0 h-64">
                <ZoneArt id={c.team.zoneId} className="size-full opacity-60" />
                <span className="absolute inset-0 bg-linear-to-b from-base/10 to-base" />
              </div>
            )}
            <div className="relative mx-auto max-w-[1240px] animate-fade px-8 pt-6 pb-16">
              <Button size="sm" onClick={back}><ArrowLeft /> Todos</Button>
              <div className="mt-14 mb-8 flex flex-wrap items-end gap-5">
                <LevelRing c={c} size={84} />
                <div className="flex-1">
                  <h1>{name}</h1>
                  <div className="mt-1 flex items-center gap-2"><Badge tone={tone} dot className="bg-card">{text}</Badge>{c.team?.zoneId && <span className="text-soft">{zone(data.names, c.team.zoneId)}</span>}</div>
                </div>
                <Button variant="primary" onClick={() => go("builds", id)}>Abrir build</Button>
              </div>
              <Stats items={[
                { label: "Poder", value: int(c.power) },
                { label: "Pontos livres", value: int(c.freePoints), hint: c.tree ? `${c.tree.spent} de ${c.tree.budget} gastos` : "Abra a mochila no jogo para ler" },
                { label: "XP por hora", value: c.rate ? compact(c.rate.xpPerHour) : "—", hint: c.rate ? undefined : "Sem caçada medida nesta zona" },
                { label: "Próximo nível", value: c.hoursToLevel === null ? "—" : duration(c.hoursToLevel) },
              ]} />
              <div className="mt-6 grid items-start gap-6 lg:grid-cols-2">
                <div className="space-y-6">
                  <Panel title="Equipados" aside={c.gearOutdated ? <Badge tone="warn">Mudou no jogo</Badge> : c.gearSeenAt !== null && `Lidos ${ago(c.gearSeenAt, now)}`}>
                    {c.gearOutdated && <div className="mb-5"><Note kind="warn">Os itens de {name} mudaram depois da última leitura. Abra a mochila no jogo (tecla I) para atualizar.</Note></div>}
                    {c.worn.length === 0 ? <p className="text-mute">Nenhum item lido.</p> : <><Doll worn={c.worn} /><Verdicts c={c} /></>}
                  </Panel>
                  <Chase c={c} names={data.names} />
                </div>
                <Panel title="Atributos" aside={c.stats && `Lidos ${ago(c.statsSeenAt, now)}`}>
                  {c.stats ? (
                    <dl className="grid grid-cols-2 gap-x-8 gap-y-2.5">
                      {SHEET.filter((k) => sheet[k] !== undefined || (k === "maxHp" && sheet.hp !== undefined)).map((k) => {
                        const [label, value] = stat(k, sheet[k] ?? sheet.hp);
                        return <div key={k} className="flex items-center gap-2"><StatIcon name={k} /><dt className="flex-1 text-soft">{label}</dt><dd className="font-medium">{value}</dd></div>;
                      })}
                    </dl>
                  ) : <Note>O jogo só envia a ficha do campeão em foco. Ela é lida sozinha quando você passar por {name} no jogo.</Note>}
                </Panel>
              </div>
              <h2 className="mt-10 mb-4 text-[20px] leading-7 tracking-[-0.03em]">O que melhorar</h2>
              <RecommendationList items={(recommendations.data ?? []).filter((t) => t.recommendation.championIds.includes(id))} art={art} empty="Nada a melhorar com os dados atuais." />
              {sessions.length > 0 && (
                <>
                  <h2 className="mt-10 mb-4 text-[20px] leading-7 tracking-[-0.03em]">Últimas caçadas</h2>
                  <Table head={["Início", "Zona", "Duração", "XP/h", "Ouro/h"]}>
                    {sessions.map((s) => (
                      <tr key={s.session.startedAt}>
                        <td className={cell}>{dateTime(s.session.startedAt)}</td><td className={cell}>{zone(data.names, s.session.placeId)}</td>
                        <td className={cell}>{duration(s.hours)}</td><td className={cell}>{compact(s.xpPerHour)}</td><td className={cell}>{compact(s.goldPerHour)}</td>
                      </tr>
                    ))}
                  </Table>
                </>
              )}
            </div>
          </div>
        );
      }}
    </Loaded>
  );
}
