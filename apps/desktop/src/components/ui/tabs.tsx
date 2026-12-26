import { Tabs as Primitive } from "radix-ui";
import type { ReactNode } from "react";

export function Tabs({ tabs, value, onChange }: { tabs: [string, string, ReactNode][]; value?: string; onChange?: (v: string) => void }) {
  return (
    <Primitive.Root defaultValue={value === undefined ? tabs[0]?.[0] : undefined} value={value} onValueChange={onChange}>
      <Primitive.List className="mb-5 flex gap-5 border-b border-line">
        {tabs.map(([id, label]) => (
          <Primitive.Trigger key={id} value={id} className="-mb-px border-b-2 border-transparent pb-2 text-soft hover:text-ink data-[state=active]:border-brass data-[state=active]:text-ink">
            {label}
          </Primitive.Trigger>
        ))}
      </Primitive.List>
      {tabs.map(([id, , content]) => <Primitive.Content key={id} value={id} tabIndex={-1}>{content}</Primitive.Content>)}
    </Primitive.Root>
  );
}
