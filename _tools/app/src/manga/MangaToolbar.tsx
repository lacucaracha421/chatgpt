import { useId, type ReactNode } from "react";
import { BookmarkIcon, BookOpenIcon, FolderIcon, GlobeAltIcon } from "@heroicons/react/24/outline";
import { ViewOptionsLabel } from "../shared/ui/ViewOptionsMenu";
import { useGraphite } from "../layout/AppShell";
import { useWorkspaceChrome } from "../layout/WorkspaceChromeContext";
import { ViewToolbar } from "../layout/ViewToolbar";
import type { ViewChromeSpec } from "../layout/WorkspaceChrome";
import { Menu } from "../shared/ui/Menu";
import { SectionBar } from "../shared/ui/SectionBar";
import { displayDateTime } from "../shared/displayDate";
import "./mangaGraphite.css";

export type MangaSource = "all" | "bookmarked" | "local" | "somi";
const sourceOptions = [
  { value: "all" as const, label: "카탈로그" }, { value: "bookmarked" as const, label: "북마크" }, { value: "local" as const, label: "로컬" },
  { value: "somi" as const, label: "소미" },
];

const sourceIcons = { all: GlobeAltIcon, bookmarked: BookmarkIcon, local: FolderIcon, somi: BookOpenIcon };

function MangaSources({ source, onChange }: { source: MangaSource; onChange(source: MangaSource): void }) {
  const group = useId();
  return <div className="manga-sources" role="radiogroup" aria-label="망가 출처">
    <div className="workspace-group-label">망가</div>
    {sourceOptions.map(({ value, label }) => {
      const Icon = sourceIcons[value];
      return <label key={value}>
        <input type="radio" name={group} checked={source === value} onChange={() => onChange(value)} />
        <Icon aria-hidden="true" />{label}
      </label>;
    })}
  </div>;
}

/** The source switch as the section bar under the top bar; the 보기 menu sits at its right end. */
export function MangaSourceControl({ value, onChange, trailing }: {
  value: MangaSource; onChange: (source: MangaSource) => void; localCount?: number; bookmarkCount?: number; trailing?: ReactNode;
}) {
  return <SectionBar label="망가 출처" className="manga-section-bar" value={value} onChange={onChange} trailing={trailing} options={sourceOptions} />;
}

/** One choice of the 망가 보기 menu (언어, 정렬): a labelled radio group. */
export type MangaViewChoice = { label: string; value: string; options: readonly { value: string; label: string }[]; onChange(value: string): void };

/** 보기 for 망가, the same trigger as the Asset and Collections 보기: each choice is a labelled group of options. */
export function MangaViewMenu({ choices }: { choices: MangaViewChoice[] }) {
  return <Menu label="보기" align="end" triggerClassName="asset-toolbar__quiet-menu" groupLabels
    trigger={<ViewOptionsLabel />}
    items={choices.flatMap(choice => choice.options.map(option => ({ id: `${choice.label}:${option.value}`, label: option.label, group: choice.label,
      selected: choice.value === option.value, onSelect: () => choice.onChange(option.value) })))} />;
}

export function MangaToolbar({ source, onSourceChange, countLabel, filterToken, quickFilter, controls, refreshedAt, actions, chrome, ariaLabel = "망가 도구" }: {
  source: MangaSource; onSourceChange: (source: MangaSource) => void; localCount?: number; bookmarkCount?: number;
  countLabel?: string; filterToken?: ReactNode; quickFilter?: ReactNode; controls?: ReactNode; refreshedAt?: string | null;
  actions?: ReactNode; chrome?: ViewChromeSpec; ariaLabel?: string;
}) {
  const workspace = useWorkspaceChrome();
  const graphite = useGraphite();
  const summary = <>{filterToken}{countLabel && <span className="manga-toolbar__count">{countLabel}</span>}</>;
  const tools = <>
    <div className="manga-toolbar__refresh">
      {quickFilter}
      {refreshedAt && <time dateTime={refreshedAt}>갱신 {displayDateTime(refreshedAt, new Date(), { withTime: true })}</time>}
      {actions}
    </div>
    {controls}
  </>;
  // In Graphite only the source selector moves when the sidebar closes. Keep
  // filters and the query together, ahead of the same right-aligned controls.
  const inSidebar = graphite && chrome && workspace?.targets.navigation && !workspace.indexHidden.manga;
  const sectionBar = !inSidebar && <SectionBar placement="toolbar" label="망가 출처" className="manga-section-bar"
    value={source} onChange={onSourceChange} options={sourceOptions}
    afterSwitch={!graphite && summary} trailing={!graphite && tools} />;
  return <ViewToolbar sectionBar={sectionBar} sidebarArea="manga" ariaLabel={ariaLabel}
    title={inSidebar ? sourceOptions.find(option => option.value === source)!.label : "망가"}
    titleAccessory={graphite && summary}
    trailingAction={graphite && <div className="manga-toolbar__tools">{tools}</div>}
    chrome={inSidebar ? { ...chrome, navigation: <><MangaSources source={source} onChange={onSourceChange} />{chrome.navigation}</> } : chrome} />;
}
