import { X } from "lucide-react";
import { Dialog as Primitive } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { Button } from "./button";

interface Props {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
  /** Slides in from the side instead of opening centred. */
  side?: boolean;
}

export function Dialog({ open, onClose, title, children, side }: Props) {
  return (
    <Primitive.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Primitive.Portal>
        <Primitive.Overlay className="fixed inset-0 z-40 bg-[#0a151c]/70" />
        <Primitive.Content
          aria-describedby={undefined}
          className={cn(
            "scroll-thin fixed z-50 overflow-y-auto border-line bg-panel p-6 shadow-2xl shadow-black/50",
            side ? "inset-y-0 right-0 w-[min(520px,92vw)] border-l" : "top-1/2 left-1/2 max-h-[85vh] w-[min(560px,92vw)] -translate-1/2 rounded-lg border",
          )}
        >
          <div className="mb-4 flex items-start justify-between gap-4">
            <Primitive.Title className="text-xl">{title}</Primitive.Title>
            <Primitive.Close asChild><Button variant="ghost" size="icon" aria-label="Fechar"><X /></Button></Primitive.Close>
          </div>
          {children}
        </Primitive.Content>
      </Primitive.Portal>
    </Primitive.Root>
  );
}
