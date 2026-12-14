import { createContext, Fragment } from "react";
import { ChevronDownIcon, ChevronRightIcon, PlusIcon } from "@heroicons/react/24/outline";
import { Menu, type MenuItem } from "../shared/ui/Menu";
import "./BrowseHeader.css";

export const ShelfDropContext = createContext<string | null>(null);

type Crumb = { name: string; onOpen: () => void; secondary?: boolean };
export function BrowsePath({ parents, name, count }: { parents: (Crumb | false | null | undefined)[]; name: string; count?: number }) {
  return <span className="series-breadcrumb">
    {parents.map((item, index) => item && <Fragment key={index}>
      <button className={item.secondary ? "series-parent" : undefined} onClick={item.onOpen}>{item.name}</button>
      <ChevronRightIcon aria-hidden="true" />
    </Fragment>)}
    <span>{name}</span>
    {count !== undefined && <small className="series-header-count">{count.toLocaleString()}장</small>}
  </span>;
}

export function BrowseAddMenu({ items, disabled }: { items: MenuItem[]; disabled: boolean }) {
  return <Menu label="추가" align="end" triggerClassName="series-add" disabled={disabled}
    trigger={<><PlusIcon aria-hidden="true" />추가<ChevronDownIcon aria-hidden="true" /></>} items={items} />;
}
