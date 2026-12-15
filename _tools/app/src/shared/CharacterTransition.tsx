import { useLayoutEffect, useState, type ReactNode } from "react";
import { Button } from "./ui/Button";
import "./CharacterTransition.css";

type Identity = { id: string; name: string };

/** Keep the last acknowledged identity across reloads, empty pages and skipped cards. */
export function useReviewIdentity(id?: string, name?: string) {
  const [active, setActive] = useState<Identity | null>(null);
  useLayoutEffect(() => {
    if (id && !active) setActive({ id, name: name || id });
  }, [id, name, active]);
  return { previous: active && id && active.id !== id ? active : null, acknowledge: setActive };
}

export function CharacterTransition({ previous, name, series, count, references, children, onStart, keyboard, disabled }: {
  previous: string; name: string; series?: string; count?: number; references?: ReactNode;
  children?: ReactNode; onStart: () => void; keyboard?: boolean; disabled?: boolean;
}) {
  return <section className="character-transition" aria-label="캐릭터 변경">
    <div className="character-transition__inner">
      <div role="status" aria-atomic="true">
        <p>{previous} → 다음 캐릭터</p>
        <h3>{name}</h3>
        <p>{[series, count != null && `${count.toLocaleString()}장`].filter(Boolean).join(" · ")}</p>
      </div>
      {references}
      <Button variant="primary" disabled={disabled} onClick={onStart} data-review-start="">
        {name} 확인 시작{keyboard && <kbd>Enter</kbd>}
      </Button>
      {children}
    </div>
  </section>;
}
