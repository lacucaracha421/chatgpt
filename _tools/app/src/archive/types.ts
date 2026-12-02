export type ArchiveMediaKind = "image" | "video";

export type ArchiveMediaFilter = "all" | ArchiveMediaKind;

export type ArchiveSortKey = "name" | "mtime" | "size" | "duration" | "recent";

export type ArchiveSortDirection = "asc" | "desc";

export type ArchiveScopeKind = "folder" | "favorites" | "recent" | "tag";

export type ArchiveRoot = {
  id: string;
  name: string;
  rootPath: string;
  sortOrder: number;
  createdAt: string;
  lastScannedAt: string | null;
  accessible: boolean;
  itemCount: number;
  folderCount: number;
  totalBytes: number;
};

export type ArchiveFolder = {
  id: string;
  rootId: string;
  relPath: string;
  parentRelPath: string | null;
  name: string;
  directItemCount: number;
  recursiveItemCount: number;
  totalBytes: number;
  coverItemId: string | null;
  favorite: boolean;
  tags: string[];
};

export type ArchiveItem = {
  id: string;
  rootId: string;
  relPath: string;
  folderRelPath: string;
  fileName: string;
  mediaKind: ArchiveMediaKind;
  extension: string;
  byteSize: number;
  mtimeMs: number;
  width: number | null;
  height: number | null;
  durationMs: number | null;
  favorite: boolean;
  lastViewedAt: string | null;
  resumeMs: number;
  tags: string[];
};

export type ArchiveTagCount = {
  name: string;
  itemCount: number;
  folderCount: number;
};

export type ArchiveListing = {
  folders: ArchiveFolder[];
  items: ArchiveItem[];
  totalItems: number;
  rootAccessible: boolean;
};

export type ArchiveQuery = {
  scope?: ArchiveScopeKind;
  rootId?: string | null;
  folderRelPath?: string | null;
  recursive: boolean;
  mediaKind?: ArchiveMediaFilter | null;
  search?: string | null;
  tag?: string | null;
  sort?: ArchiveSortKey;
  direction?: ArchiveSortDirection;
  limit?: number;
  offset?: number;
};

export type ArchiveScanReport = {
  rootId: string;
  accessible: boolean;
  scannedFiles: number;
  added: number;
  relinked: number;
  updated: number;
  removed: number;
  folders: number;
};

export type ArchiveTrashResult = {
  trashedItems: number;
  trashedFolders: number;
  failures: string[];
};

export type ArchiveItemProbe = {
  id: string;
  width: number | null;
  height: number | null;
  durationMs: number | null;
};
