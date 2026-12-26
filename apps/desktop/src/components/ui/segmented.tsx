import { ToggleGroup } from "radix-ui";
import type { ReactNode } from "react";

interface Props<T extends string> {
  label: string;
  value: T;
  options: readonly (readonly [T, ReactNode])[];
  onChange: (value: T) => void;
}

export function Segmented<T extends string>({ label, value, options, onChange }: Props<T>) {
  return (
    <ToggleGroup.Root type="single" aria-label={label} value={value} onValueChange={(v) => v && onChange(v as T)} className="flex w-fit flex-wrap gap-0.5 rounded-lg bg-inset p-0.5">
      {options.map(([id, text]) => (
        <ToggleGroup.Item key={id} value={id}
          className="flex h-8 items-center gap-1.5 rounded-md px-3 text-[13px] font-medium text-soft transition-colors hover:text-ink data-[state=on]:bg-card data-[state=on]:text-ink data-[state=on]:shadow-card dark:data-[state=on]:bg-line-strong/60 [&_svg]:size-3.5">
          {text}
        </ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}
