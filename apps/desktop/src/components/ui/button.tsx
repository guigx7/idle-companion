import { cva, type VariantProps } from "class-variance-authority";
import type { ComponentProps } from "react";
import { cn } from "@/lib/cn";

const styles = cva(
  "inline-flex items-center justify-center gap-2 rounded-md font-medium whitespace-nowrap transition-colors disabled:opacity-50 [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        primary: "bg-brass text-[#11212b] hover:bg-[#ecba62]",
        secondary: "border border-line bg-raised hover:border-soft",
        ghost: "text-soft hover:bg-raised hover:text-ink",
        danger: "border border-bad/50 text-bad hover:bg-bad/10",
      },
      size: { md: "h-9 px-3.5 text-sm", sm: "h-7.5 px-2.5 text-[13px]", icon: "size-8" },
    },
    defaultVariants: { variant: "secondary", size: "md" },
  },
);

export function Button({ className, variant, size, ...props }: ComponentProps<"button"> & VariantProps<typeof styles>) {
  return <button type="button" className={cn(styles({ variant, size }), className)} {...props} />;
}
