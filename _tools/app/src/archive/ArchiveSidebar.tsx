import {
  ChevronDownIcon,
  ChevronRightIcon,
  ClockIcon,
  ExclamationTriangleIcon,
  FolderIcon,
  HeartIcon,
  TagIcon,
} from "@heroicons/react/24/outline";
import { useMemo, useState } from "react";
import { ContextMenu, type ContextMenuItem } from "../shared/ui/ContextMenu";
import { SectionLabel } from "../shared/ui/SectionLabel";
import { buildFolderTree, type FolderTreeNode } from "./format";
import type { ArchiveFolder, ArchiveRoot, ArchiveScopeKind, ArchiveTagCount } from "./types";

export type ArchiveLocation =
  | { scope: "favorites" }
  | { scope: "recent" }
  | { scope: "tag"; tag: string }
  | { scope: "folder"; rootId: string; folderRelPath: string };

type Props = {
  roots: ArchiveRoot[];
  foldersByRoot: Record<string, ArchiveFolder[]>;
  tags: ArchiveTagCount[];
  location: ArchiveLocation;
  scanningRootId: string | null;
  onSelectLocation: (next: ArchiveLocation) => void;
  onScanRoot: (rootId: string) => void;
  onRenameRoot: (root: ArchiveRoot) => void;
  onRemoveRoot: (root: ArchiveRoot) => void;
  onRevealFolder: (rootId: string, folderRelPath: string) => void;
};

export function ArchiveSidebar({
  roots,
  foldersByRoot,
  tags,
  location,
  scanningRootId,
  onSelectLocation,
  onScanRoot,
  onRenameRoot,
  onRemoveRoot,
  onRevealFolder,
}: Props) {
  const [collapsedRoots, setCollapsedRoots] = useState<Record<string, boolean>>({});
  const [expandedFolders, setExpandedFolders] = useState<Record<string, boolean>>({});

  const toggleRoot = (rootId: string) => {
    setCollapsedRoots((prev) => ({ ...prev, [rootId]: !prev[rootId] }));
  };

  const toggleFolder = (key: string) => {
    setExpandedFolders((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const isQuickSelected = (scope: ArchiveScopeKind) => location.scope === scope;

  return (
    <nav className="archive-sidebar" aria-label="서고 탐색">
      <div className="archive-sidebar__top">
        <button
          type="button"
          className="archive-sidebar__nav-row"
          aria-current={isQuickSelected("favorites") ? "page" : undefined}
          onClick={() => onSelectLocation({ scope: "favorites" })}
        >
          <HeartIcon className="archive-sidebar__icon" aria-hidden="true" />
          <span className="archive-sidebar__label">즐겨찾기</span>
        </button>
        <button
          type="button"
          className="archive-sidebar__nav-row"
          aria-current={isQuickSelected("recent") ? "page" : undefined}
          onClick={() => onSelectLocation({ scope: "recent" })}
        >
          <ClockIcon className="archive-sidebar__icon" aria-hidden="true" />
          <span className="archive-sidebar__label">최근 본 항목</span>
        </button>
      </div>

      <div className="archive-sidebar__section">
        <SectionLabel title="폴더" className="workspace-section-label" />

        {roots.length === 0 ? (
          <p className="archive-sidebar__empty">연결된 폴더가 없습니다.</p>
        ) : (
          <ul className="archive-sidebar__roots">
            {roots.map((root) => (
              <RootBranch
                key={root.id}
                root={root}
                folders={foldersByRoot[root.id] ?? []}
                collapsed={Boolean(collapsedRoots[root.id])}
                expandedFolders={expandedFolders}
                location={location}
                scanning={scanningRootId === root.id}
                onToggleRoot={() => toggleRoot(root.id)}
                onToggleFolder={toggleFolder}
                onSelectLocation={onSelectLocation}
                onScanRoot={() => onScanRoot(root.id)}
                onRenameRoot={() => onRenameRoot(root)}
                onRemoveRoot={() => onRemoveRoot(root)}
                onRevealRoot={() => onRevealFolder(root.id, "")}
              />
            ))}
          </ul>
        )}
      </div>

      {tags.length > 0 && (
        <div className="archive-sidebar__section">
          <SectionLabel title="태그" className="workspace-section-label" />
          <div className="archive-sidebar__tags">
            {tags.map((tag) => {
              const selected = location.scope === "tag" && location.tag === tag.name;
              const total = tag.itemCount + tag.folderCount;
              return (
                <button
                  key={tag.name}
                  type="button"
                  className="archive-sidebar__tag"
                  aria-current={selected ? "page" : undefined}
                  onClick={() => onSelectLocation({ scope: "tag", tag: tag.name })}
                >
                  <TagIcon aria-hidden="true" />
                  <span>{tag.name}</span>
                  <span className="archive-sidebar__tag-count">{total}</span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </nav>
  );
}

function RootBranch({
  root,
  folders,
  collapsed,
  expandedFolders,
  location,
  scanning,
  onToggleRoot,
  onToggleFolder,
  onSelectLocation,
  onScanRoot,
  onRenameRoot,
  onRemoveRoot,
  onRevealRoot,
}: {
  root: ArchiveRoot;
  folders: ArchiveFolder[];
  collapsed: boolean;
  expandedFolders: Record<string, boolean>;
  location: ArchiveLocation;
  scanning: boolean;
  onToggleRoot: () => void;
  onToggleFolder: (key: string) => void;
  onSelectLocation: (next: ArchiveLocation) => void;
  onScanRoot: () => void;
  onRenameRoot: () => void;
  onRemoveRoot: () => void;
  onRevealRoot: () => void;
}) {
  const tree = useMemo(() => buildFolderTree(folders), [folders]);
  const selected =
    location.scope === "folder" &&
    location.rootId === root.id &&
    location.folderRelPath === "";

  const menuItems: ContextMenuItem[] = [
    { id: "scan", label: scanning ? "스캔 중…" : "다시 스캔", disabled: scanning, onSelect: onScanRoot },
    { id: "reveal", label: "탐색기에서 열기", onSelect: onRevealRoot },
    { id: "rename", label: "표시 이름 변경", onSelect: onRenameRoot },
    { id: "remove", label: "서고에서 연결 해제", destructive: true, separatorBefore: true, onSelect: onRemoveRoot },
  ];

  return (
    <li className="archive-sidebar__root">
      <ContextMenu items={menuItems}>
        <div className="archive-sidebar__tree-row" data-selected={selected ? "true" : undefined}>
          <button
            type="button"
            className="archive-sidebar__chevron"
            aria-label={collapsed ? `${root.name} 펼치기` : `${root.name} 접기`}
            onClick={onToggleRoot}
            disabled={tree.length === 0}
          >
            {tree.length > 0 ? (
              collapsed ? <ChevronRightIcon aria-hidden="true" /> : <ChevronDownIcon aria-hidden="true" />
            ) : null}
          </button>
          <button
            type="button"
            className="archive-sidebar__tree-btn"
            aria-current={selected ? "page" : undefined}
            aria-description={root.rootPath}
            onClick={() => onSelectLocation({ scope: "folder", rootId: root.id, folderRelPath: "" })}
          >
            {root.accessible ? (
              <FolderIcon className="archive-sidebar__icon" aria-hidden="true" />
            ) : (
              <ExclamationTriangleIcon className="archive-sidebar__icon is-offline" aria-hidden="true" />
            )}
            <span className="archive-sidebar__label">{root.name}</span>
            <span className="archive-sidebar__count">{root.itemCount.toLocaleString("ko-KR")}</span>
          </button>
        </div>
      </ContextMenu>

      {!collapsed && tree.length > 0 && (
        <ul className="archive-sidebar__tree">
          {tree.map((node) => (
            <FolderBranch
              key={node.folder.id}
              node={node}
              depth={1}
              expandedFolders={expandedFolders}
              location={location}
              onToggleFolder={onToggleFolder}
              onSelectLocation={onSelectLocation}
              onRevealFolder={() => onSelectLocation({ scope: "folder", rootId: node.folder.rootId, folderRelPath: node.folder.relPath })}
            />
          ))}
        </ul>
      )}
    </li>
  );
}

function FolderBranch({
  node,
  depth,
  expandedFolders,
  location,
  onToggleFolder,
  onSelectLocation,
}: {
  node: FolderTreeNode;
  depth: number;
  expandedFolders: Record<string, boolean>;
  location: ArchiveLocation;
  onToggleFolder: (key: string) => void;
  onSelectLocation: (next: ArchiveLocation) => void;
  onRevealFolder?: () => void;
}) {
  const { folder, children } = node;
  const key = `${folder.rootId}:${folder.relPath}`;
  const isSelected =
    location.scope === "folder" &&
    location.rootId === folder.rootId &&
    location.folderRelPath === folder.relPath;
  const isAncestor =
    location.scope === "folder" &&
    location.rootId === folder.rootId &&
    location.folderRelPath.startsWith(`${folder.relPath}/`);
  const expanded = expandedFolders[key] ?? isAncestor;

  return (
    <li className="archive-sidebar__tree-item">
      <div
        className="archive-sidebar__tree-row"
        data-selected={isSelected ? "true" : undefined}
        style={{ paddingLeft: `${Math.min(depth, 5) * 14}px` }}
      >
        <button
          type="button"
          className="archive-sidebar__chevron"
          aria-label={expanded ? `${folder.name} 접기` : `${folder.name} 펼치기`}
          onClick={() => onToggleFolder(key)}
          disabled={children.length === 0}
        >
          {children.length > 0 ? (
            expanded ? <ChevronDownIcon aria-hidden="true" /> : <ChevronRightIcon aria-hidden="true" />
          ) : null}
        </button>
        <button
          type="button"
          className="archive-sidebar__tree-btn"
          aria-current={isSelected ? "page" : undefined}
          aria-description={folder.relPath}
          onClick={() =>
            onSelectLocation({
              scope: "folder",
              rootId: folder.rootId,
              folderRelPath: folder.relPath,
            })
          }
        >
          <FolderIcon className="archive-sidebar__icon" aria-hidden="true" />
          <span className="archive-sidebar__label">{folder.name}</span>
          {folder.favorite && <span className="archive-sidebar__fav-dot" aria-label="즐겨찾기" />}
          <span className="archive-sidebar__count">{folder.recursiveItemCount.toLocaleString("ko-KR")}</span>
        </button>
      </div>
      {expanded && children.length > 0 && (
        <ul className="archive-sidebar__tree">
          {children.map((child) => (
            <FolderBranch
              key={child.folder.id}
              node={child}
              depth={depth + 1}
              expandedFolders={expandedFolders}
              location={location}
              onToggleFolder={onToggleFolder}
              onSelectLocation={onSelectLocation}
            />
          ))}
        </ul>
      )}
    </li>
  );
}
