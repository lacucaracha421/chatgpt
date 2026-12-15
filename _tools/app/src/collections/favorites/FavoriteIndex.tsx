import { useId, type ReactNode } from "react";
import { DDay } from "../../shared/ui/DDay";
import type { favoriteIndex, FavoriteFilter } from "./model";
import "./favoriteIndex.css";

type Index = ReturnType<typeof favoriteIndex>;

export function FavoriteIndex({ index, onFilter, onOpen, portrait }: {
  index: Index;
  onFilter(filter: FavoriteFilter): void;
  onOpen(target: Index["visible"][number]["target"]): void;
  portrait(row: Index["birthdays"][number]): ReactNode;
}) {
  const name = useId();
  return <nav className="favorite-index" aria-label="캐릭터 탐색">
    <div role="radiogroup" aria-label="분류함">
      <div className="favorite-index__label">분류함</div>
      {index.scopes.map(({ value, label, count }) => <label className="favorite-index__row" key={value}>
        <input type="radio" name={name} checked={index.scope === value} aria-label={`${label} ${count}`}
          onChange={() => onFilter({ scope: value })}
          onClick={() => { if (index.scope === value && index.series) onFilter({ scope: value }); }} />
        <span>{label}</span><small>{count}</small>
      </label>)}
    </div>
    {!!index.groups.length && <div role="group" aria-label="시리즈">
      <div className="favorite-index__label">시리즈</div>
      {index.groups.map(({ value, label, count }) => <button type="button" className="favorite-index__row" key={value}
        aria-label={`${label} ${count}명`} aria-pressed={index.series?.value === value}
        onClick={() => onFilter({ scope: index.scope, series: index.series?.value === value ? undefined : value })}>
        <span>{label}</span><small>{count}</small>
      </button>)}
    </div>}
    {!!index.birthdays.length && <div className="favorite-index__birthdays" role="group" aria-label="다가오는 생일">
      <div className="favorite-index__label">다가오는 생일</div>
      {index.birthdays.map(row => <button type="button" className="favorite-index__row" key={row.target.id} onClick={() => onOpen(row.target)}>
        <span className="favorite-index__portrait" aria-hidden="true">{portrait(row)}</span>
        <span>{row.target.displayName}</span>{" "}<DDay as="text" days={row.days} />
      </button>)}
    </div>}
  </nav>;
}
