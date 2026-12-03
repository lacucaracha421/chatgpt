import type { HTMLAttributes } from "react";

export type SignalTone = "orange" | "teal" | "ochre" | "moss" | "danger" | "muted";

type SignalDotProps = Omit<HTMLAttributes<HTMLSpanElement>, "children"> & {
  tone: SignalTone;
  /** Provide a label only when the dot conveys standalone semantic state not already named by adjacent text. */
  label?: string;
};

/** 6px hardware LED indicator: communicates status by color instead of explanatory text. */
export function SignalDot({ tone, label, className, ...props }: SignalDotProps) {
  const classes = ["ui-signal-dot", `ui-signal-dot--${tone}`, className].filter(Boolean).join(" ");
  return (
    <span
      {...props}
      className={classes}
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    />
  );
}
