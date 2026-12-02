import type { ArchiveFolder } from "./types";

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const decimals = unit === 0 ? 0 : value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(decimals)} ${units[unit]}`;
}

export function formatDurationMs(durationMs: number | null | undefined): string {
  if (!durationMs || durationMs <= 0) return "";
  const totalSec = Math.floor(durationMs / 1000);
  const hours = Math.floor(totalSec / 3600);
  const minutes = Math.floor((totalSec % 3600) / 60);
  const seconds = totalSec % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return hours > 0 ? `${hours}:${pad(minutes)}:${pad(seconds)}` : `${minutes}:${pad(seconds)}`;
}

export function formatShortDate(ms: number | null | undefined): string {
  if (!ms || ms <= 0) return "";
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return "";
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}.${m}.${day}`;
}

export type FolderTreeNode = {
  folder: ArchiveFolder;
  children: FolderTreeNode[];
};

export function folderDepth(relPath: string): number {
  return relPath ? relPath.split("/").filter(Boolean).length : 0;
}

export function buildFolderTree(folders: ArchiveFolder[]): FolderTreeNode[] {
  const byRel = new Map<string, FolderTreeNode>();
  const roots: FolderTreeNode[] = [];
  const sorted = [...folders].sort(
    (a, b) => folderDepth(a.relPath) - folderDepth(b.relPath) || a.name.localeCompare(b.name, "ko"),
  );
  for (const folder of sorted) {
    byRel.set(folder.relPath, { folder, children: [] });
  }
  for (const folder of sorted) {
    const node = byRel.get(folder.relPath);
    if (!node) continue;
    if (folder.parentRelPath && byRel.has(folder.parentRelPath)) {
      byRel.get(folder.parentRelPath)!.children.push(node);
    } else {
      roots.push(node);
    }
  }
  return roots;
}

export function breadcrumbSegments(folderRelPath: string): { label: string; relPath: string }[] {
  if (!folderRelPath) return [];
  const parts = folderRelPath.split("/").filter(Boolean);
  const out: { label: string; relPath: string }[] = [];
  let acc = "";
  for (const part of parts) {
    acc = acc ? `${acc}/${part}` : part;
    out.push({ label: part, relPath: acc });
  }
  return out;
}
