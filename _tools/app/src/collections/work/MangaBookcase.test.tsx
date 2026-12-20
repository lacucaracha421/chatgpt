import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MangaBookcase, type MangaWorkData } from "./MangaBookcase";
import * as dimensions from "../mangaDimensions";
afterEach(() => { cleanup(); vi.unstubAllGlobals(); vi.restoreAllMocks(); });
const volumes=[1,2,3].map(n=>({id:`v${n}`,volumeNumber:n,editionIndex:0,displayLabel:String(n),coverArtworkId:`a${n}`,localReleaseDate:n===3?"2026-12-01":null,isbn13:null,releaseStatus:n===3?"upcoming" as const:"released" as const}));
const manga:MangaWorkData={volumes,activeVolumeId:"v1",editionIndex:0,focuses:[],ownedNumbers:[1],scope:"",revision:"",ownership:null,management:null};
describe("printed-spine bookcase",()=>{
  it("renders only the old and new picked spine when the selected volume changes", () => {
    const measure = vi.spyOn(dimensions, "mangaPixels");
    const many = Array.from({ length: 115 }, (_, index) => ({ ...volumes[0], id: `m${index}`, volumeNumber: index + 1, displayLabel: String(index + 1) }));
    const data = { ...manga, volumes: many, activeVolumeId: "m0" };
    const view = render(<MangaBookcase manga={data} privacy onPick={() => undefined} />);
    measure.mockClear();
    view.rerender(<MangaBookcase manga={{ ...data, activeVolumeId: "m60" }} privacy onPick={() => undefined} />);
    expect(screen.getByRole("button", { name: "61권 보기" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "1권 보기" })).toHaveAttribute("aria-pressed", "false");
    expect(measure).toHaveBeenCalledTimes(2);
  });
});

// jsdom has no PointerEvent constructor or layout; declare the gesture coordinates.
function pointer(node: HTMLElement, type: string, x: number, y = 8) {
  const event = new MouseEvent(type, { bubbles: true, clientX: x, clientY: y, button: 0 });
  Object.defineProperties(event, { pointerId: { value: 1 }, pointerType: { value: "touch" }, isPrimary: { value: true } });
  fireEvent(node, event);
}
function tabletBookcase(touchTargets = true) {
  const onPick = vi.fn();
  const view = render(<MangaBookcase list touchTargets={touchTargets} manga={{ ...manga, activeVolumeId: null }} privacy={false} onPick={onPick} />);
  screen.getAllByRole("button", { name: /권 보기$/ }).forEach((spine, index) => {
    spine.getBoundingClientRect = () => ({ left: 24 + index * 32, width: 30, right: 54 + index * 32, top: 16, bottom: 136, height: 120, x: 24 + index * 32, y: 16, toJSON: () => null });
  });
  return { onPick, track: view.container.querySelector<HTMLElement>(".home-shelf__track")! };
}
describe("tablet book area taps", () => {
  it("does not pick after a swipe, even when it returns to the starting point", () => {
    const { onPick, track } = tabletBookcase();
    const spine = screen.getByRole("button", { name: "2권 보기" });
    pointer(spine, "pointerdown", 70); pointer(track, "pointermove", 110); pointer(spine, "pointerup", 70);
    fireEvent.click(spine, { detail: 1 });
    expect(onPick).not.toHaveBeenCalled();
  });
  it("picks a direct spine tap once and preserves keyboard activation", () => {
    const { onPick } = tabletBookcase();
    const spine = screen.getByRole("button", { name: "2권 보기" });
    pointer(spine, "pointerdown", 70); pointer(spine, "pointerup", 70); fireEvent.click(spine, { detail: 1 });
    expect(onPick).toHaveBeenCalledExactlyOnceWith("v2");
    fireEvent.click(spine, { detail: 0 }); expect(onPick).toHaveBeenCalledTimes(1);
    expect(document.querySelectorAll(".manga-shelf-out")).toHaveLength(1);
  });
});
