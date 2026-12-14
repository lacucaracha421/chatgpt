import type { AssetDurationFilter } from "../shared/assetDurationFilter";
import { usePrivacy } from "../privacy/PrivacyContext";
import { useGraphite } from "../layout/AppShell";
import { ArrowsUpDownIcon, ViewColumnsIcon } from "@heroicons/react/24/outline";
import { useContext, type MouseEvent, type ReactNode } from "react";
import { ActiveFilterChip } from "../shared/ui/ActiveFilterChip";
import { SegmentedControl } from "../shared/ui/SegmentedControl";
import { viewFilterLabel } from "../shared/viewFilterLabel";
import { FolderAddContext, FolderRegistrationContext } from "../characters/FolderRegistrationContext";
import type { AlbumEntry, AssetAspectFilter, AssetMediaFilter, AssetSort, AssetView, ClassificationEntry, CollectionSummary } from "../library/types";
import { ViewToolbar } from "../layout/ViewToolbar";
import { GalleryViewMenu } from "./GalleryViewMenu";

export const MEDIA_OPTIONS: { value: AssetMediaFilter; label: string }[] = [
  { value: "all", label: "전체" },
  { value: "images", label: "이미지" },
  { value: "videos", label: "영상" },
];

type AssetToolbarProps = {
  scopeControl?: ReactNode;
  scopeHelp?: ReactNode;
  galleryLayout?: "masonry" | "justified";
  onGalleryLayoutChange?: (layout: "masonry" | "justified") => void;
  view: AssetView;
  classifications: ClassificationEntry[];
  albums: AlbumEntry[];
  sort: AssetSort;
  mediaFilter: AssetMediaFilter;
  aspectFilter: AssetAspectFilter;
  durationFilter?: AssetDurationFilter;
  onDurationFilterChange?: (filter: AssetDurationFilter) => void;
  metadataVisible: boolean;
  privacyMode: boolean;
  thumbnailRowHeight: number;
  /** Absent where the place keeps its own fixed order (a series picker or its excluded list). */
  onSortChange?: (sort: AssetSort) => void;
  onMediaFilterChange?: (filter: AssetMediaFilter) => void;
  onAspectFilterChange?: (filter: AssetAspectFilter) => void;
  onMetadataVisibleChange: (value: boolean) => void;
  onPrivacyModeChange: (value: boolean) => void;
  onThumbnailRowHeightChange: (value: number) => void;
  hideThumbnailSize?: boolean;
  collections?: CollectionSummary[];
  onReshuffle: () => void;
  inspectorOpen?: boolean;
  inspectorAvailable?: boolean;
  onInspectorOpenChange?: (open: boolean) => void;
  /** Replaces the location title (an artist page names its artist). */
  title?: string;
  /** Extra header content after the title, e.g. artist actions. */
  titleAccessory?: ReactNode;
  /** Screen-specific tools placed directly before 검색 and 보기. */
  trailingAccessory?: ReactNode;
  /** Header content before the title, e.g. the 내용 검색 badge. */
  titleLeading?: ReactNode;
  /** Rendered in place of the plain title (a series breadcrumb); `title` still names the place. */
  titleContent?: ReactNode;
  separateMediaFilter?: boolean;
  /** Place-specific status beside the privacy status (a series' automation recovery). */
  status?: ReactNode;
  actions?: ReactNode;
  ariaLabel?: string;
};

// 상단바는 선택 상태와 무관하게 제목·보기 설정·창 제어 슬롯을 고정한다.
// 선택 작업은 SelectionBar(갤러리 위 고정 바)에서 수행한다.
export function AssetToolbar({
  scopeControl, scopeHelp, galleryLayout = "masonry", onGalleryLayoutChange, view: rawView, classifications, albums, collections = [], sort, mediaFilter, aspectFilter, durationFilter = "all", onDurationFilterChange, metadataVisible, privacyMode, thumbnailRowHeight,
  onSortChange, onMediaFilterChange, onAspectFilterChange, onMetadataVisibleChange, onPrivacyModeChange, onThumbnailRowHeightChange, hideThumbnailSize = false, onReshuffle, inspectorOpen = false, inspectorAvailable = false, onInspectorOpenChange, title, titleAccessory, trailingAccessory, titleLeading, titleContent, separateMediaFilter, status, actions, ariaLabel = "자산 도구",
}: AssetToolbarProps) {
  const graphite = useGraphite();
  const {nsfwFilter} = usePrivacy();
  void metadataVisible;
  void onMetadataVisibleChange;
  void onPrivacyModeChange;
  const addMenu = useContext(FolderAddContext);
  const registration = useContext(FolderRegistrationContext);
  const view = rawView.kind === "home" || rawView.kind === "notes" || rawView.kind === "exchange" || rawView.kind === "similarity_review" || rawView.kind === "settings" || rawView.kind === "manga" || rawView.kind === "artists"
    ? ({ kind: "classification", classificationId: null } as const)
    : rawView;
  const filterable = (rawView.kind === "classification" || rawView.kind === "unsorted" || rawView.kind === "album" || rawView.kind === "creator") && Boolean(onMediaFilterChange || onAspectFilterChange);
  const showMediaSwitch = !separateMediaFilter && filterable && Boolean(onMediaFilterChange);
  const hiddenFilterLabel = filterable ? viewFilterLabel("all", aspectFilter, mediaFilter === "images" ? "all" : durationFilter) : null;
  const fullFilterLabel = filterable && onMediaFilterChange ? viewFilterLabel(mediaFilter, aspectFilter, mediaFilter === "images" ? "all" : durationFilter) : null;
  const clearViewFilters = (event: MouseEvent<HTMLButtonElement>) => {
    onAspectFilterChange?.("all");
    onDurationFilterChange?.("all");
    event.currentTarget.closest('[role="toolbar"]')?.querySelector<HTMLElement>('.asset-toolbar__quiet-menu')?.focus();
  };
  const clearSort = (event: MouseEvent<HTMLButtonElement>) => {
    onSortChange?.("newest");
    event.currentTarget.closest('[role="toolbar"]')?.querySelector<HTMLElement>('.asset-toolbar__quiet-menu')?.focus();
  };
  // 내용 검색 results keep their relevance order: no sort choice.
  const ranked = rawView.kind === "description_search";
  const location = title ?? (view.kind === "description_search" ? view.query : view.kind === "creator" ? "작가" : view.kind === "collection" ? collections.find((entry) => entry.id === view.collectionId)?.name ?? "컬렉션" : view.kind === "unsorted" ? "정리함" : view.kind === "trash" ? "휴지통" : view.kind === "album" ? albums.find((entry) => entry.id === view.albumId)?.name ?? "앨범" : view.kind === "collections" ? "컬렉션" : view.kind === "albums" ? "앨범" : view.kind === "classification" ? classifications.find((entry) => entry.id === view.classificationId)?.name ?? "전체" : "전체");
  const sortLabel = ranked ? "관련도순" : ({ newest: "최신순", oldest: "오래된순", favorites: "좋아요순", random: "랜덤" } as const)[sort];
  const nonDefaultSort = !ranked && Boolean(onSortChange) && sort !== "newest" ? sortLabel : null;
  const summary = [sortLabel, galleryLayout === "masonry" ? "폭포수" : "같은 높이", fullFilterLabel, privacyMode ? "비공개" : "", nsfwFilter ? "NSFW 필터" : ""].filter(Boolean).join(" · ");
  const showInspectorButton = Boolean(graphite && inspectorAvailable && onInspectorOpenChange);
  const viewControls = <GalleryViewMenu scopeControl={scopeControl} scopeHelp={scopeHelp} galleryLayout={galleryLayout} onGalleryLayoutChange={onGalleryLayoutChange} sort={sort} onSortChange={ranked ? undefined : onSortChange} onReshuffle={onReshuffle}
      mediaFilter={filterable ? mediaFilter : undefined}
      thumbnailRowHeight={thumbnailRowHeight} onThumbnailRowHeightChange={onThumbnailRowHeightChange} hideThumbnailSize={hideThumbnailSize}
      aspectFilter={filterable ? aspectFilter : undefined} onAspectFilterChange={filterable ? onAspectFilterChange : undefined}
      durationFilter={durationFilter} onDurationFilterChange={filterable ? onDurationFilterChange : undefined}
      inspectorOpen={inspectorOpen} inspectorAvailable={inspectorAvailable} onInspectorOpenChange={showInspectorButton ? undefined : onInspectorOpenChange} />;

  return <>
    <ViewToolbar title={location} titleContent={titleContent} actions={actions} ariaLabel={ariaLabel} titlePrefix={titleLeading} titleAccessory={<>{registration}{titleAccessory}{hiddenFilterLabel && <ActiveFilterChip label={hiddenFilterLabel} onClear={clearViewFilters} />}{nonDefaultSort && <ActiveFilterChip label={nonDefaultSort} groupLabel="보기 정렬" clearLabel="정렬 초기화" icon={<ArrowsUpDownIcon aria-hidden="true" />} onClear={clearSort} />}</>} trailingAction={<div className="asset-toolbar__controls" ref={element => { element?.querySelector(".asset-toolbar__quiet-menu")?.setAttribute("aria-description", summary); }}>{addMenu}{trailingAccessory}{showMediaSwitch && onMediaFilterChange && <SegmentedControl className="asset-toolbar__media-switch" label="종류" options={MEDIA_OPTIONS} value={mediaFilter} onChange={onMediaFilterChange} />}{viewControls}
        {showInspectorButton && onInspectorOpenChange &&
          <button className="asset-toolbar__info" type="button" aria-label="에셋 정보" aria-keyshortcuts="I" aria-pressed={inspectorOpen} onClick={() => onInspectorOpenChange(!inspectorOpen)}>
            <ViewColumnsIcon aria-hidden="true" />
          </button>}
      </div>} chrome={{
      summary,
      status: privacyMode || nsfwFilter || status ? <>{status}{(privacyMode || nsfwFilter) && <span>{[privacyMode ? "비공개 모드" : "", nsfwFilter ? "NSFW 필터" : ""].filter(Boolean).join(" · ")}</span>}</> : undefined,
    }} />
  </>;
}
