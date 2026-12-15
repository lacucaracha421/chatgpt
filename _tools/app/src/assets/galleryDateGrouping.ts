import { useSyncExternalStore } from "react";
import type { AssetSort } from "../library/types";

const STORAGE_KEY = "lakomics.assets.groupDates.v1";
let transientValue: boolean | null = null;
const listeners = new Set<() => void>();

function readDateGrouping(): boolean {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw === "false") return false;
    if (raw === "true") return true;
    return true;
  } catch {
    return transientValue ?? true;
  }
}

/** Only chronological results keep each collection day together. */
export function isDateSort(sort: AssetSort | null | undefined) {
  return sort === "newest" || sort === "oldest";
}

/** Whether date-sorted Asset galleries break into per-day headings (true) or flow continuously (false). */
export function useDateGrouping(): [boolean, (value: boolean) => void] {
  const enabled = useSyncExternalStore(
    (callback) => {
      listeners.add(callback);
      return () => {
        listeners.delete(callback);
      };
    },
    readDateGrouping,
    () => true,
  );
  const save = (value: boolean) => {
    transientValue = value;
    try {
      localStorage.setItem(STORAGE_KEY, String(value));
    } catch {
      // Browsing also works without persistent storage.
    }
    listeners.forEach((listener) => listener());
  };
  return [enabled, save];
}
