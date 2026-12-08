import { MagnifyingGlassIcon, XMarkIcon } from "@heroicons/react/24/outline";
import { swapSearchResults } from "../shared/motion/viewSwap";

/** A view's plain text search; the 찾기 palette applies typed text through `onApply`. */
export type ChromeSearchSpec = {
  scope: string;
  query: string;
  label: string;
  placeholder?: string;
  /** True when the view renders an inline search field in the toolbar, so the duplicate query badge is omitted. */
  inline?: boolean;
  onApply: (query: string) => void;
};

export function ChromeQueryBadge({ search }: { search?: ChromeSearchSpec }) {
  if (!search?.query.trim() || search.inline) return null;
  return <span className="chrome-query" aria-description={search.query}><MagnifyingGlassIcon aria-hidden="true" /><span>{search.query}</span>
    <button type="button" aria-label="검색 해제" onClick={() => swapSearchResults(() => search.onApply(""))}><XMarkIcon aria-hidden="true" /></button>
  </span>;
}
