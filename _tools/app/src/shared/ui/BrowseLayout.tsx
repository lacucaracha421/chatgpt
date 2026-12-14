import type { ReactNode } from "react";
import { ChevronDownIcon, ChevronUpIcon } from "@heroicons/react/24/outline";
import { Button } from "./Button";

type ShelfToolsProps = {
  label: string;
  folded: boolean;
  setFolded: (value: boolean) => void;
  controls?: string;
  children?: ReactNode;
};

export function ShelfTools({ label, folded, setFolded, controls, children }: ShelfToolsProps) {
  return <>
    <Button size="icon" variant="ghost" aria-label={label + (folded ? " 펼치기" : " 접기")}
      aria-expanded={!folded} aria-controls={controls} onClick={() => setFolded(!folded)}>
      {folded ? <ChevronDownIcon aria-hidden="true" /> : <ChevronUpIcon aria-hidden="true" />}
    </Button>
    {children}
  </>;
}

export function BrowseFilters({ children, media }: { children?: ReactNode; media: ReactNode }) {
  return <div className="series-filter-row character-scope-row">{children}{media}</div>;
}
