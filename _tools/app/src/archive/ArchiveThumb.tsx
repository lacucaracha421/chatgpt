import { useEffect, useRef, useState } from "react";
import { archiveThumbnailUrl } from "../assets/mediaUrl";

type Props = {
  itemId: string;
  alt: string;
};

/**
 * Viewport-gated thumbnail: only requests `/archive-thumb/<id>` once the card enters or nears
 * the viewport (`rootMargin: 250px`), preventing offscreen items in large folders from clogging
 * the native thumbnail queue ahead of visible cards.
 */
export function ArchiveThumb({ itemId, alt }: Props) {
  const hostRef = useRef<HTMLSpanElement | null>(null);
  const [visible, setVisible] = useState(() => typeof IntersectionObserver === "undefined");

  useEffect(() => {
    if (visible) return;
    const node = hostRef.current;
    if (!node || typeof IntersectionObserver === "undefined") {
      setVisible(true);
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setVisible(true);
          observer.disconnect();
        }
      },
      { rootMargin: "250px 0px" },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [visible, itemId]);

  return (
    <span ref={hostRef} className="archive-thumb-slot">
      {visible && (
        <img
          src={archiveThumbnailUrl(itemId)}
          alt={alt}
          decoding="async"
          draggable={false}
        />
      )}
    </span>
  );
}
