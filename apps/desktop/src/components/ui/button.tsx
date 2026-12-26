import { cva, type VariantProps } from "class-variance-authority";
import type { ComponentProps } from "react";
import { cn } from "@/lib/cn";

const styles = cva(
  "inline-flex shrink-0 items-center justify-center gap-1.5 rounded-md font-medium whitespace-nowrap transition-colors disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        primary: "bg-ink text-(--base) hover:bg-ink/85",
        secondary: "border border-line bg-card text-ink shadow-card hover:border-line-strong hover:bg-inset",
        ghost: "text-soft hover:bg-inset hover:text-ink",
        danger: "bg-bad text-white hover:bg-bad/85 dark:text-black",
      },
      size: { md: "h-9 px-3.5 text-[14px]", sm: "h-8 px-2.5 text-[13px]", icon: "size-8" },
    },
    defaultVariants: { variant: "secondary", size: "md" },
  },
);

export function Button({ className, variant, size, ...props }: ComponentProps<"button"> & VariantProps<typeof styles>) {
  return <button type="button" className={cn(styles({ variant, size }), className)} {...props} />;
}
