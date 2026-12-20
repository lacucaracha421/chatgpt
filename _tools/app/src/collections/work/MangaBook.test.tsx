import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MangaBook } from "./MangaBook";
import { WorkZoomObject, WorkZoomProvider, WorkZoomStage } from "./WorkZoom";
afterEach(() => { cleanup(); vi.restoreAllMocks(); });
const props = { src: "/cover", title: "위치 WATCH", author: "작가 이름", volumeNumber: 2, volumeTitle: "2권", focus: null, privacy: false, onReady: vi.fn() };
describe("turnable manga book", () => {
  it("pinches without turning, stays blocked until both fingers lift, then supports a new single-finger drag", () => {
    const { container } = render(<WorkZoomProvider workId="manga"><WorkZoomStage><WorkZoomObject><MangaBook {...props}/></WorkZoomObject></WorkZoomStage></WorkZoomProvider>);
    const book = screen.getByRole('group', { name: '책' });
    fireEvent.pointerDown(book, { pointerType: 'touch', button: 0, pointerId: 1, clientX: 100, clientY: 100 });
    fireEvent.pointerDown(book, { pointerType: 'touch', button: 0, pointerId: 2, clientX: 200, clientY: 100 });
    fireEvent.pointerMove(book, { pointerType: 'touch', pointerId: 2, clientX: 300, clientY: 100 });
    expect(container.querySelector('.work-zoom-object')).toHaveAttribute('data-zoom', '2');
    expect(book).toHaveAttribute('data-angle', '0');
    fireEvent.pointerUp(book, { pointerType: 'touch', pointerId: 2 });
    fireEvent.pointerMove(book, { pointerType: 'touch', pointerId: 1, clientX: 160, clientY: 100 });
    expect(book).toHaveAttribute('data-angle', '0');
    fireEvent.pointerUp(book, { pointerType: 'touch', pointerId: 1 });
    fireEvent.pointerDown(book, { pointerType: 'touch', button: 0, pointerId: 3, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(book, { pointerType: 'touch', pointerId: 3, clientX: 150, clientY: 100 });
    expect(book).toHaveAttribute('data-angle', '30');
  });
  it("masks all printed art in privacy mode", () => {
    const ready = vi.fn(); const { container } = render(<MangaBook {...props} privacy onReady={ready} />);
    expect(container.querySelector('img')).toBeNull(); expect(container.querySelector('.manga-jspine')).toBeNull();
    expect(ready).toHaveBeenCalled();
  });
  it("ignores an old decode after changing away from and back to the same cover", async () => {
    const ready = vi.fn(); const view = render(<MangaBook {...props} onReady={ready} />);
    const front = view.container.querySelector<HTMLImageElement>('.manga-bb-front img')!;
    const pending: (() => void)[] = [];
    Object.defineProperty(front, "decode", { value: () => new Promise<void>(resolve => pending.push(resolve)) });
    fireEvent.load(front);
    view.rerender(<MangaBook {...props} src="/other" onReady={ready} />);
    view.rerender(<MangaBook {...props} onReady={ready} />);
    await act(async () => view.container.querySelectorAll('img').forEach(image => fireEvent.load(image)));
    await act(async () => pending[0]()); expect(ready).not.toHaveBeenCalled();
    await act(async () => pending[1]()); expect(ready).toHaveBeenCalled();
  });
});
