import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { commandErrorMessage } from "../library/errorMessage";
import type { IngestOutcome, LibraryGateway } from "../library/types";
import { nativeDropClaimed } from "./dropClaims";

export type NativeFileDropEvent =
  | { type: "enter"; paths: string[]; position: { x: number; y: number } }
  | { type: "over"; position: { x: number; y: number } }
  | { type: "drop"; paths: string[]; position: { x: number; y: number } }
  | { type: "leave" }
  | { type: "cancel" };

export type DropSubscriber = (handler: (event: NativeFileDropEvent) => void) => Promise<() => void>;
export type NativeFileDragDisposition = "internal" | "external" | "mixed" | "unknown";

export const subscribeToTauriDrops: DropSubscriber = async (handler) =>
  getCurrentWebview().onDragDropEvent((event) => handler(event.payload as NativeFileDropEvent));

export type DropProgress = { current: number; total: number };
export type IngestionWork = {
  kind: "ingestion" | "drag_out" | "preparation";
  id: string;
  total: number;
  completed: number;
  added: number;
  exactDuplicates: Array<{ fileName: string; existingAssetId: string }>;
  reviewPending: Array<{ fileName: string; reviewId: string }>;
  failures: Array<{ fileName: string; message: string }>;
  status: "running" | "completed" | "failed";
};

type UseFileDropOptions = {
  subscribe: DropSubscriber;
  enabled: boolean;
  classificationId: string | null;
  libraryRoot?: string | null;
  concurrency?: number;
  ingestMedia: LibraryGateway["ingestMedia"];
  onIngested?: (result: IngestOutcome) => void;
  onBatchFinished?: () => void;
  onFatalError?: (message: string) => void;
  onNativeDragEvent?: (event: NativeFileDropEvent, disposition: NativeFileDragDisposition) => void;
};

export type FileDropState = {
  importPaths: (paths: string[], destination?: string | null) => void;
  progress: DropProgress | null;
  over: boolean;
  works: IngestionWork[];
  retryFailed: (workId: string) => void;
  dismissWork: (workId: string) => void;
};

export function useFileDrop(options: UseFileDropOptions): FileDropState {
  const { subscribe } = options;
  const [progress, setProgress] = useState<DropProgress | null>(null);
  const [over, setOver] = useState(false);
  const [works, setWorks] = useState<IngestionWork[]>([]);
  const optionsRef = useRef(options);
  const enqueueRef = useRef<(paths: string[], destination: string | null, workId?: string) => void>(() => undefined);
  const workContexts = useRef(new Map<string, { classificationId: string | null; failedPaths: string[] }>());

  useLayoutEffect(() => {
    optionsRef.current = options;
  }, [options]);

  const retryFailed = useCallback((workId: string) => {
    const context = workContexts.current.get(workId);
    if (!context?.failedPaths.length) return;
    enqueueRef.current(context.failedPaths, context.classificationId, workId);
  }, []);

  const dismissWork = useCallback((workId: string) => {
    workContexts.current.delete(workId);
    setWorks((current) => current.filter((work) => work.id !== workId));
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    let pendingBatches = 0;
    let queue = Promise.resolve();
    let dragContainsExternalPaths: boolean | null = null;
    let dragDisposition: NativeFileDragDisposition = "unknown";

    const enqueue = (paths: string[], destination: string | null, existingWorkId?: string) => {
      if (!active || paths.length === 0) return;
      const workId = existingWorkId ?? crypto.randomUUID();
      workContexts.current.set(workId, { classificationId: destination, failedPaths: [] });
      setWorks((current) => existingWorkId
        ? current.map((work) => work.id === workId ? emptyWork(workId, paths.length) : work)
        : [...current, emptyWork(workId, paths.length)]);
      pendingBatches += 1;
      queue = queue.then(async () => {
        let added = 0;
        const exactDuplicates: IngestionWork["exactDuplicates"] = [];
        const reviewPending: IngestionWork["reviewPending"] = [];
        const failures: IngestionWork["failures"] = [];
        const failedPaths: string[] = [];
        let nextIndex = 0;
        let completed = 0;
        if (!active) return;
        setProgress({ current: 0, total: paths.length });
        const ingestNext = async () => {
          while (active && nextIndex < paths.length) {
            const sourcePath = paths[nextIndex++];
            try {
              const result = await optionsRef.current.ingestMedia({
                sourcePath,
                classificationId: destination,
                sourceUrl: null,
                importSource: "direct",
                importBatchId: workId,
              });
              if (!active) return;
              if (result.status === "added") added += 1;
              if (result.status === "exact_duplicate") {
                exactDuplicates.push({ fileName: fileName(sourcePath), existingAssetId: result.existingAssetId });
              }
              if (result.status === "review_pending") {
                reviewPending.push({ fileName: fileName(sourcePath), reviewId: result.reviewId });
              }
              optionsRef.current.onIngested?.(result);
            } catch (error) {
              if (!active) return;
              const message = commandErrorMessage(error, "파일을 저장하지 못했습니다.");
              failures.push({ fileName: fileName(sourcePath), message });
              failedPaths.push(sourcePath);
            }
            completed += 1;
            setProgress({ current: completed, total: paths.length });
            const counts = {
              completed,
              added,
              exactDuplicates: [...exactDuplicates],
              reviewPending: [...reviewPending],
              failures: [...failures],
            };
            setWorks((current) => current.map((work) => work.id === workId
              ? { ...work, ...counts }
              : work));
          }
        };
        // Keep other drops queued and bound CPU/decode load within this batch.
        const workers = Math.max(1, Math.min(optionsRef.current.concurrency ?? 3, paths.length));
        await Promise.all(Array.from({ length: workers }, ingestNext));
        if (!active) return;
        optionsRef.current.onBatchFinished?.();
        workContexts.current.set(workId, { classificationId: destination, failedPaths });
        setWorks((current) => current.map((work) => work.id === workId
          ? { ...work, completed: paths.length, failures, status: failures.length > 0 ? "failed" : "completed" }
          : work));
      }).finally(() => {
        pendingBatches -= 1;
        if (active && pendingBatches === 0) setProgress(null);
      });
    };
    enqueueRef.current = enqueue;

    void subscribe((incoming) => {
      if (!active) return;
      const event = incoming;
      if (event.type === "cancel" || event.type === "leave") {
        optionsRef.current.onNativeDragEvent?.(event, dragDisposition);
        dragContainsExternalPaths = null;
        dragDisposition = "unknown";
        setOver(false);
        return;
      }
      if (!optionsRef.current.enabled) {
        dragContainsExternalPaths = null;
        dragDisposition = "unknown";
        setOver(false);
        return;
      }
      // A piece that claims its own drops (Home's 전송 tile) keeps them out of the import.
      if (nativeDropClaimed(event.position)) {
        if (event.type === "drop") { dragContainsExternalPaths = null; dragDisposition = "unknown"; }
        setOver(false);
        return;
      }
      if (event.type === "enter") {
        const root = optionsRef.current.libraryRoot;
        dragDisposition = classifyPaths(event.paths, root);
        dragContainsExternalPaths = dragDisposition === "external" || dragDisposition === "mixed";
        optionsRef.current.onNativeDragEvent?.(event, dragDisposition);
        setOver(dragContainsExternalPaths);
        return;
      }
      if (event.type === "over") {
        optionsRef.current.onNativeDragEvent?.(event, dragDisposition);
        setOver(dragContainsExternalPaths ?? true);
        return;
      }
      const root = optionsRef.current.libraryRoot;
      const dropDisposition = classifyPaths(event.paths, root);
      optionsRef.current.onNativeDragEvent?.(event, dropDisposition);
      dragContainsExternalPaths = null;
      dragDisposition = "unknown";
      setOver(false);
      const externalPaths = root
        ? event.paths.filter((p) => !isInsideLibrary(p, root))
        : event.paths;
      if (externalPaths.length === 0) return;
      enqueue(externalPaths, optionsRef.current.classificationId);
    }).then((stop) => {
      if (active) unlisten = stop;
      else stop();
    }).catch((error: unknown) => {
      if (!active) return;
      const message = commandErrorMessage(error, "파일 놓기를 시작하지 못했습니다.");
      optionsRef.current.onFatalError?.(message);
    });
    return () => {
      active = false;
      enqueueRef.current = () => undefined;
      unlisten?.();
    };
  }, [subscribe]);

  const importPaths = useCallback((paths: string[], destination?: string | null) => {
    const current = optionsRef.current;
    if (!current.enabled) return;
    const external = current.libraryRoot ? paths.filter((path) => !isInsideLibrary(path, current.libraryRoot!)) : paths;
    if (external.length) enqueueRef.current(external, destination === undefined ? current.classificationId : destination);
  }, []);

  return { progress, over, works, retryFailed, dismissWork, importPaths };
}

function emptyWork(id: string, total: number): IngestionWork {
  return {
    kind: "ingestion",
    id,
    total,
    completed: 0,
    added: 0,
    exactDuplicates: [],
    reviewPending: [],
    failures: [],
    status: "running",
  };
}

function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path;
}

function classifyPaths(paths: string[], root?: string | null): NativeFileDragDisposition {
  if (paths.length === 0) return "unknown";
  if (!root) return "external";
  const internalCount = paths.filter((path) => isInsideLibrary(path, root)).length;
  if (internalCount === 0) return "external";
  if (internalCount === paths.length) return "internal";
  return "mixed";
}

function isInsideLibrary(path: string, root: string): boolean {
  const normalize = (p: string) => p.replace(/\\/g, "/").toLowerCase().replace(/\/+$/, "");
  const normalizedPath = normalize(path);
  const normalizedRoot = normalize(root);
  return normalizedPath === normalizedRoot || normalizedPath.startsWith(normalizedRoot + "/");
}
