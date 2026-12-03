import type { HTMLAttributes, PropsWithChildren, Ref } from "react";

export type RecessedBayTone = "neutral" | "teal" | "orange" | "cream";

type RecessedBayProps = HTMLAttributes<HTMLDivElement> & {
  tone?: RecessedBayTone;
  /** Renders diagonal corner registration brackets (e.g. transfer/drop bay). */
  corners?: boolean;
  active?: boolean;
  ref?: Ref<HTMLDivElement>;
};

/** Machined #101010 recessed slot container reused by transfer bays, drop zones, and compact wells. */
export function RecessedBay({
  tone = "neutral",
  corners = false,
  active = false,
  className,
  children,
  ref,
  ...props
}: PropsWithChildren<RecessedBayProps>) {
  const classes = [
    "ui-recessed-bay",
    tone !== "neutral" ? `ui-recessed-bay--${tone}` : "",
    corners ? "ui-recessed-bay--corners" : "",
    className,
  ].filter(Boolean).join(" ");
  return (
    <div ref={ref} {...props} className={classes} data-active={active || undefined}>
      {children}
    </div>
  );
}
