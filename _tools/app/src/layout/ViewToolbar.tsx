import { ChevronLeftIcon } from "@heroicons/react/24/outline";
import { useContext, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Button } from "../shared/ui/Button";
import { SidebarOpenIcon } from "../shared/ui/SidebarIcons";
import { WindowControls } from "./WindowControls";
import { ChromeContribution, type ViewChromeSpec } from "./WorkspaceChrome";
import { HistoryBackContext, useWorkspaceChrome } from "./WorkspaceChromeContext";
import { ChromeQueryBadge } from "./ChromeSearch";

import type { SectionDrop } from "../shared/ui/useSectionDrop";

type ViewToolbarProps = {
  sectionDrop?: SectionDrop;
  sectionBar?: ReactNode;
  /** Explicit area name for isolated views without WorkspaceNavigation (e.g. MangaToolbar tests). */
  sidebarArea?: string;
  title: string;
  titleContent?: ReactNode;
  /** Local navigation takes the history button's place. Badges go in titlePrefix. */
  leadingAction?: ReactNode;
  titlePrefix?: ReactNode;
  titleAccessory?: ReactNode;
  trailingAction?: ReactNode;
  ariaLabel?: string;
  children?: ReactNode;
  actions?: ReactNode;
  chrome?: ViewChromeSpec;
};

export function ViewToolbar({ title, titleContent, leadingAction, titlePrefix, titleAccessory, trailingAction, ariaLabel, children, actions, chrome, sectionDrop, sectionBar, sidebarArea }: ViewToolbarProps) {
  const workspace = useWorkspaceChrome();
  const historyBack = useContext(HistoryBackContext);
  const historyButton = !leadingAction && workspace?.targets.header && historyBack
    ? <button type="button" className="graphite-back" aria-label="뒤로 가기" onClick={() => historyBack()}><ChevronLeftIcon aria-hidden="true" /></button>
    : null;
  const reopenArea = workspace
    ? (workspace.hiddenIndexArea ?? (sidebarArea && workspace.indexHidden[sidebarArea] ? sidebarArea : null))
    : null;
  const reopenButton = reopenArea && workspace
    ? <Button type="button" size="icon" variant="ghost" aria-label="사이드바 보이기" onClick={() => workspace.setIndexHidden(reopenArea, false)}><SidebarOpenIcon aria-hidden="true" /></Button>
    : null;
  const leading = <>{historyButton}{reopenButton}{leadingAction}{titlePrefix}</>;
  const place = (header: ReactNode) => workspace?.targets.header ? createPortal(header, workspace.targets.header) : header;
  if (workspace && chrome) {
    return <>
      <ChromeContribution title={title} spec={chrome} />
      {sectionDrop?.overlay}
      {place(<header ref={sectionDrop?.barRef} className={`view-toolbar view-toolbar--context${sectionBar ? " view-toolbar--with-sections" : ""}`} role="toolbar" aria-label={ariaLabel} data-tauri-drag-region="deep">
        {leading}
        <h2 className={sectionBar ? "view-toolbar__title--sr" : undefined} aria-description={title}>{sectionDrop ? sectionDrop.title(titleContent ?? title, sectionDrop.area ?? title) : titleContent ?? title}</h2>
        {sectionBar}
        {titleAccessory}
        <ChromeQueryBadge search={chrome.search} />
        <div className="chrome-context-status">{chrome.status}</div>
        {trailingAction}
        {!workspace.targets.actions && chrome.actions && <div className="view-toolbar__view-actions">{chrome.actions}</div>}
      </header>)}
    </>;
  }
  return <>{sectionDrop?.overlay}{place(
    <header ref={sectionDrop?.barRef} className={`view-toolbar${sectionBar ? " view-toolbar--with-sections" : ""}`} role="toolbar" aria-label={ariaLabel} data-tauri-drag-region="deep">
      {leading}
      <h2 className={sectionBar ? "view-toolbar__title--sr" : undefined}>{sectionDrop ? sectionDrop.title(titleContent ?? title, sectionDrop.area ?? title) : titleContent ?? title}</h2>
      {sectionBar}
      {titleAccessory}
      {children && <div className="view-toolbar__content">{children}</div>}
      <div className="view-toolbar__actions">
        {trailingAction}
        {actions && <div className="view-toolbar__view-actions">{actions}</div>}
        {!workspace && <WindowControls />}
      </div>
    </header>
  )}</>;
}
