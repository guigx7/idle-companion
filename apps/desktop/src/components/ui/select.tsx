import { Check, ChevronDown } from "lucide-react";
import { Select as Primitive } from "radix-ui";
import { cn } from "@/lib/cn";

interface Props<T extends string> {
  label: string;
  value: T;
  options: readonly (readonly [T, string])[];
  onChange: (value: T) => void;
  showLabel?: boolean;
  className?: string;
}

/** Radix forbids empty values, so "all" style options use this marker. */
const EMPTY = "__empty";

export function Select<T extends string>({ label, value, options, onChange, showLabel, className }: Props<T>) {
  return (
    <div className={cn("min-w-0", className)}>
      {showLabel && <span className="mb-1 block text-[13px] text-soft">{label}</span>}
      <Primitive.Root value={value || EMPTY} onValueChange={(v) => onChange((v === EMPTY ? "" : v) as T)}>
        <Primitive.Trigger
          aria-label={label}
          className="flex h-9 w-full items-center justify-between gap-2 rounded-md border border-line bg-panel px-3 text-left hover:border-soft"
        >
          <span className="truncate"><Primitive.Value /></span>
          <Primitive.Icon><ChevronDown className="size-4 text-soft" /></Primitive.Icon>
        </Primitive.Trigger>
        <Primitive.Portal>
          <Primitive.Content position="popper" sideOffset={4} className="z-50 max-h-(--radix-select-content-available-height) min-w-(--radix-select-trigger-width) overflow-hidden rounded-md border border-line bg-raised shadow-xl shadow-black/40">
            <Primitive.Viewport className="p-1">
              {options.map(([id, text]) => (
                <Primitive.Item key={id || EMPTY} value={id || EMPTY} className="flex cursor-pointer items-center justify-between gap-4 rounded px-2.5 py-1.5 outline-none data-highlighted:bg-line">
                  <Primitive.ItemText>{text}</Primitive.ItemText>
                  <Primitive.ItemIndicator><Check className="size-4 text-brass" /></Primitive.ItemIndicator>
                </Primitive.Item>
              ))}
            </Primitive.Viewport>
          </Primitive.Content>
        </Primitive.Portal>
      </Primitive.Root>
    </div>
  );
}
