import { useEffect, useRef, useState } from "react";
import type { AssetImageText, LibraryGateway } from "../../library/types";

type Entry = { text: AssetImageText | null; busy: boolean };

const REFRESH_STEP_DWELL_MS = 300;

/** Keep the outgoing image's data while StableImage decodes its replacement. */
export function useImageText(assetId: string | null, gateway?: Pick<LibraryGateway, "assetImageText" | "refreshAssetImageText">) {
  const [entries, setEntries] = useState<Record<string, Entry>>({});
  const cached = useRef(entries);
  cached.current = entries;
  const seenAssetRef = useRef<string | null>(null);
  const refreshedIdsRef = useRef(new Set<string>());
  useEffect(() => {
    refreshedIdsRef.current.clear();
  }, [gateway]);
  useEffect(() => {
    if (!assetId) {
      seenAssetRef.current = null;
      refreshedIdsRef.current.clear();
      return;
    }
    const isStep = seenAssetRef.current !== null && seenAssetRef.current !== assetId;
    seenAssetRef.current = assetId;
    if (!gateway?.assetImageText) return;
    let active = true;
    let refreshTimer: ReturnType<typeof setTimeout> | undefined;
    const update = (text: AssetImageText | null, busy: boolean) => {
      if (!active) return;
      setEntries(previous => previous[assetId]?.text?.digest === text?.digest && previous[assetId]?.busy === busy
        ? previous : { ...previous, [assetId]: { text, busy } });
    };
    const runRefresh = async (local: AssetImageText | null) => {
      if (!active || !gateway.refreshAssetImageText || refreshedIdsRef.current.has(assetId)) return;
      refreshedIdsRef.current.add(assetId);
      try {
        const refreshed = await gateway.refreshAssetImageText(assetId);
        update(refreshed?.digest === local?.digest ? local : refreshed, false);
      } catch {
        refreshedIdsRef.current.delete(assetId);
        update(local, false);
      }
    };
    void (async () => {
      let local = cached.current[assetId]?.text ?? null;
      try { local = await gateway.assetImageText!(assetId); } catch { /* A refresh can still recover the text. */ }
      if (!active) return;
      // A missing local copy stays silent: most images have no text, so no busy label for them.
      update(local, false);
      if (!gateway.refreshAssetImageText || refreshedIdsRef.current.has(assetId)) return;
      if (isStep) {
        refreshTimer = setTimeout(() => { void runRefresh(local); }, REFRESH_STEP_DWELL_MS);
      } else {
        await runRefresh(local);
      }
    })();
    return () => {
      active = false;
      clearTimeout(refreshTimer);
    };
  }, [assetId, gateway]);
  return { entries, pending: Boolean(assetId && gateway?.assetImageText && !entries[assetId]) };
}
