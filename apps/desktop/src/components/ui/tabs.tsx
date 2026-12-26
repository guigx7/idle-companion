import { Tabs as Primitive } from "radix-ui";
import type { ReactNode } from "react";

export function Tabs({ tabs }: { tabs: [string, string, ReactNode][] }) {
  return (
    <Primitive.Root defaultValue={tabs[0]?.[0]}>
      <Primitive.List className="mb-6 flex gap-1 border-b border-line">
        {tabs.map(([id, label]) => (
          <Primitive.Trigger key={id} value={id}
            className="relative px-3 pt-1 pb-3 text-soft transition-colors after:absolute after:inset-x-3 after:-bottom-px after:h-0.5 hover:text-ink data-[state=active]:text-ink data-[state=active]:after:bg-ink">
            {label}
          </Primitive.Trigger>
        ))}
      </Primitive.List>
      {tabs.map(([id, , content]) => <Primitive.Content key={id} value={id} tabIndex={-1} className="outline-none">{content}</Primitive.Content>)}
    </Primitive.Root>
  );
}
