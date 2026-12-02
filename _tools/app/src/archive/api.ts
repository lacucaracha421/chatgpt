import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { IngestOutcome } from "../library/types";
import type {
  ArchiveFolder,
  ArchiveItemProbe,
  ArchiveListing,
  ArchiveQuery,
  ArchiveRoot,
  ArchiveScanReport,
  ArchiveTagCount,
  ArchiveTrashResult,
} from "./types";

export interface ArchiveApi {
  pickDirectory(): Promise<string | null>;
  listRoots(): Promise<ArchiveRoot[]>;
  addRoot(rootPath: string, label?: string | null): Promise<ArchiveRoot>;
  renameRoot(rootId: string, label: string): Promise<ArchiveRoot>;
  removeRoot(rootId: string): Promise<void>;
  scanRoot(rootId: string): Promise<ArchiveScanReport>;
  listRootFolders(rootId: string): Promise<ArchiveFolder[]>;
  listTags(): Promise<ArchiveTagCount[]>;
  queryListing(query: ArchiveQuery): Promise<ArchiveListing>;
  probeVideoItems?(itemIds: string[]): Promise<ArchiveItemProbe[]>;
  setItemsFavorite(itemIds: string[], favorite: boolean): Promise<void>;
  setFolderFavorite(folderId: string, favorite: boolean): Promise<void>;
  updateItemPlayback(itemId: string, resumeMs: number | null, markOpened: boolean): Promise<void>;
  setItemsTags(itemIds: string[], add: string[], remove: string[]): Promise<void>;
  setFolderTags(folderId: string, add: string[], remove: string[]): Promise<void>;
  trashEntries(itemIds: string[], folderIds: string[]): Promise<ArchiveTrashResult>;
  importToLibrary(itemIds: string[]): Promise<IngestOutcome[]>;
  openExternal(itemId: string): Promise<void>;
  revealItem(itemId: string): Promise<void>;
  revealFolder(rootId: string, folderRelPath?: string | null): Promise<void>;
}

export const tauriArchiveApi: ArchiveApi = {
  async pickDirectory() {
    const selected = await open({ directory: true, multiple: false, title: "서고에 연결할 폴더 선택" });
    return typeof selected === "string" ? selected : null;
  },
  listRoots: () => invoke<ArchiveRoot[]>("archive_list_roots"),
  addRoot: (rootPath, label) => invoke<ArchiveRoot>("archive_add_root", { rootPath, label: label ?? null }),
  renameRoot: (rootId, label) => invoke<ArchiveRoot>("archive_rename_root", { rootId, label }),
  removeRoot: (rootId) => invoke<void>("archive_remove_root", { rootId }),
  scanRoot: (rootId) => invoke<ArchiveScanReport>("archive_scan_root", { rootId }),
  listRootFolders: (rootId) => invoke<ArchiveFolder[]>("archive_list_root_folders", { rootId }),
  listTags: () => invoke<ArchiveTagCount[]>("archive_list_tags"),
  queryListing: (query) => invoke<ArchiveListing>("archive_query_listing", { query }),
  probeVideoItems: (itemIds) => invoke<ArchiveItemProbe[]>("archive_probe_video_items", { itemIds }),
  setItemsFavorite: (itemIds, favorite) => invoke<void>("archive_set_items_favorite", { itemIds, favorite }),
  setFolderFavorite: (folderId, favorite) => invoke<void>("archive_set_folder_favorite", { folderId, favorite }),
  updateItemPlayback: (itemId, resumeMs, markOpened) =>
    invoke<void>("archive_update_item_playback", { itemId, resumeMs, markOpened }),
  setItemsTags: (itemIds, add, remove) => invoke<void>("archive_set_items_tags", { itemIds, add, remove }),
  setFolderTags: (folderId, add, remove) => invoke<void>("archive_set_folder_tags", { folderId, add, remove }),
  trashEntries: (itemIds, folderIds) => invoke<ArchiveTrashResult>("archive_trash_entries", { itemIds, folderIds }),
  importToLibrary: (itemIds) => invoke<IngestOutcome[]>("archive_import_to_library", { itemIds }),
  openExternal: (itemId) => invoke<void>("archive_open_external", { itemId }),
  revealItem: (itemId) => invoke<void>("archive_reveal_item", { itemId }),
  revealFolder: (rootId, folderRelPath) =>
    invoke<void>("archive_reveal_folder", { rootId, folderRelPath: folderRelPath ?? null }),
};
