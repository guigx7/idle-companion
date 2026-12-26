import { Check, ChevronsUpDown } from "lucide-react";
import { Select as Primitive } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

interface Props<T extends string> {
  label: string;
  value: T;
  options: readonly (readonly [T, string, ReactNode?])[];
  onChange: (value: T) => void;
  className?: string;
  /** Text before the value, for filters whose value alone is ambiguous. */
  prefix?: string;
}

/** Radix forbids empty values, so "all" style options use this marker. */
const EMPTY = "__empty";

export function Select<T extends string>({ label, value, options, onChange, className, prefix }: Props<T>) {
  const icon = options.find(([id]) => id === value)?.[2];
  return (
    <Primitive.Root value={value || EMPTY} onValueChange={(v) => onChange((v === EMPTY ? "" : v) as T)}>
      <Primitive.Trigger aria-label={label}
        className={cn("flex h-9 min-w-0 items-center justify-between gap-2 rounded-md border border-line bg-card px-3 text-left shadow-card transition-colors hover:border-line-strong data-[state=open]:border-line-strong", className)}>
        <span className="flex min-w-0 items-center gap-2">
          {icon}
          {prefix && <span className="shrink-0 text-mute">{prefix}</span>}
          <span className="truncate"><Primitive.Value /></span>
        </span>
        <Primitive.Icon><ChevronsUpDown className="size-3.5 text-mute" /></Primitive.Icon>
      </Primitive.Trigger>
      <Primitive.Portal>
        <Primitive.Content position="popper" sideOffset={6} className="z-50 max-h-(--radix-select-content-available-height) min-w-(--radix-select-trigger-width) animate-pop overflow-hidden rounded-xl border border-line bg-card shadow-float">
          <Primitive.Viewport className="p-1.5">
            {options.map(([id, text, art]) => (
              <Primitive.Item key={id || EMPTY} value={id || EMPTY} className="flex min-h-9 cursor-pointer items-center justify-between gap-6 rounded-md px-2.5 py-1.5 outline-none data-highlighted:bg-inset">
                <span className="flex items-center gap-2">{art}<Primitive.ItemText>{text}</Primitive.ItemText></span>
                <Primitive.ItemIndicator><Check className="size-4" /></Primitive.ItemIndicator>
              </Primitive.Item>
            ))}
          </Primitive.Viewport>
        </Primitive.Content>
      </Primitive.Portal>
    </Primitive.Root>
  );
}
