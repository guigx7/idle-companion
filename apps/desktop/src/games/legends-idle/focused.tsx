import { champion, useOverview, zone } from "./labels";

export function Focused() {
  const { data } = useOverview();
  const focused = data?.champions.find((c) => c.team?.focused);
  if (!focused) return null;
  return (
    <span className="truncate text-soft">
      Em foco: <span className="text-ink">{champion(data?.names, focused.id)}</span>
      {focused.team?.zoneId && ` em ${zone(data?.names, focused.team.zoneId)}`}
    </span>
  );
}
