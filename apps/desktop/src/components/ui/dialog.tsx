import { X } from "lucide-react";
import { Dialog as Primitive } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { Button } from "./button";

interface Props {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  children: ReactNode;
  /** Slides in from the side instead of opening centred. */
  side?: boolean;
}

export function Dialog({ open, onClose, title, children, side }: Props) {
  return (
    <Primitive.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Primitive.Portal>
        <Primitive.Overlay className="fixed inset-0 z-40 animate-fade bg-black/30 dark:bg-black/60" />
        <Primitive.Content
          aria-describedby={undefined}
          className={cn(
            "scroll-thin fixed z-50 overflow-y-auto border border-line bg-card shadow-float",
            side ? "inset-y-2 right-2 w-[min(460px,94vw)] animate-sheet rounded-xl" : "inset-0 m-auto h-fit max-h-[85vh] w-[min(480px,92vw)] animate-pop rounded-xl",
          )}
        >
          <div className="sticky top-0 z-10 flex items-start justify-between gap-4 border-b border-line bg-card px-6 py-4">
            <Primitive.Title className="pt-1 text-[16px] leading-6">{title}</Primitive.Title>
            <Primitive.Close asChild><Button variant="ghost" size="icon" aria-label="Fechar"><X /></Button></Primitive.Close>
          </div>
          <div className="p-6">{children}</div>
        </Primitive.Content>
      </Primitive.Portal>
    </Primitive.Root>
  );
}
