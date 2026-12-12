import { createContext, useContext, useState, type ReactNode } from "react";
import type { CollectionRecordEdit, CollectionSummary, CollectionWorkRecord } from "../../library/types";
import { Toast } from "../../shared/ui/Toast";

type Write = (edit: CollectionRecordEdit) => Promise<CollectionWorkRecord>;
type Memo = { name: string; value: string | null; failed: boolean };
type Listener = (draft: Memo | undefined, saved?: CollectionWorkRecord) => void;

// Keep only unsent or failed text, in memory for this library. Two successive
// viewers of one work must also share write ordering across an exit and reopen.
function createSession(showNotice?: (id: string, name?: string) => void) {
  const drafts = new Map<string, Memo>();
  const queues = new Map<string, Promise<void>>();
  const listeners = new Map<string, Set<Listener>>();
  function notify(id: string, saved?: CollectionWorkRecord) {
    for (const listener of listeners.get(id) ?? []) listener(drafts.get(id), saved);
  }
  function watch(id: string, listener: Listener) {
    const group = listeners.get(id) ?? new Set<Listener>();
    listeners.set(id, group);
    group.add(listener);
    if (drafts.get(id)?.failed) showNotice?.(id);
    listener(drafts.get(id));
    return () => {
      group.delete(listener);
      if (!group.size) {
        listeners.delete(id);
        const draft = drafts.get(id);
        if (draft?.failed) showNotice?.(id, draft.name);
      }
    };
  }
  function write({ id, name }: Pick<CollectionSummary, "id" | "name">, edit: CollectionRecordEdit, save: Write) {
    const memo = edit.field === "memo" ? { name, value: edit.value, failed: false } : null;
    if (memo) {
      drafts.set(id, memo);
      showNotice?.(id);
      notify(id);
    }
    const operation = (queues.get(id) ?? Promise.resolve()).then(() => save(edit));
    const settled = operation.then(record => {
      if (memo && drafts.get(id) === memo) {
        drafts.delete(id);
        notify(id, record);
      }
    }, () => {
      if (memo && drafts.get(id) === memo) {
        drafts.set(id, { ...memo, failed: true });
        if (!listeners.has(id)) showNotice?.(id, name);
        notify(id);
      }
    });
    queues.set(id, settled);
    void settled.then(() => { if (queues.get(id) === settled) queues.delete(id); });
    return operation;
  }
  return { watch, write, get: (id: string) => drafts.get(id) };
}

const Session = createContext<ReturnType<typeof createSession> | null>(null);

export function WorkMemoProvider({ children, hideTitles }: { children: ReactNode; hideTitles?: boolean }) {
  const [notice, setNotice] = useState<{ id: string; name: string } | null>(null);
  const [session] = useState(() => createSession((id, name) => {
    setNotice(current => name !== undefined ? { id, name } : current?.id === id ? null : current);
  }));
  return <Session.Provider value={session}>
    {children}
    {notice && <Toast tone="error" onDismiss={() => setNotice(null)}>{hideTitles || !notice.name ? "작품" : `「${notice.name}」`} 메모를 저장하지 못했습니다. 앱을 닫기 전에 해당 작품을 다시 열어 저장해 주세요.</Toast>}
  </Session.Provider>;
}

export function useWorkMemoSession() {
  const session = useContext(Session);
  const [local] = useState(() => session ?? createSession());
  return session ?? local;
}
