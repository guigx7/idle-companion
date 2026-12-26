import { cn } from "@/lib/cn";

/** Hourglass: the open half is time passing, the solid half is what it became. */
export function Mark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" className={cn("size-6", className)} aria-hidden>
      <path d="M4.6 3.4h14.8L12 12z" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinejoin="round" />
      <path d="M12 12l8.35 9.6H3.65z" fill="currentColor" stroke="currentColor" strokeLinejoin="round" />
    </svg>
  );
}
