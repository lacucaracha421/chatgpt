import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, onTestFinished, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { AssetSummary, LibraryGateway } from "../library/types";
import { AssetViewer } from "./AssetViewer";
import { AssetInfoPanel } from "./AssetInfoPanel";
import type { AssetImageText } from "../library/types";
import { readFileSync } from "node:fs";

/** Gives the stage a 1200 x 800 box (jsdom measures none) so pointer positions map to the viewer's edge zones. */
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("uses original media and navigates only inside the loaded order", () => {
  const onActiveIdChange = vi.fn();
  render(<AssetViewer items={[asset("a", "a.gif"), asset("b", "b.png")]} activeId="a" onActiveIdChange={onActiveIdChange} onClose={vi.fn()} />);
  const dialog = screen.getByRole("dialog", { name: "a.gif" });

  expect(dialog).toHaveClass("ui-dialog--fullscreen");
  expect(screen.getByRole("img", { name: "a.gif" })).toHaveAttribute("src", "http://lakomics.localhost/asset/a");
  fireEvent.keyDown(dialog, { key: "ArrowLeft" });
  expect(onActiveIdChange).not.toHaveBeenCalled();
  fireEvent.keyDown(dialog, { key: "ArrowRight" });
  expect(onActiveIdChange).toHaveBeenCalledWith("b");
});

it("toggles favorite and moves to trash from the keyboard and buttons", () => {
  const onToggleFavorite = vi.fn();
  const onTrash = vi.fn();
  render(<AssetViewer items={[asset("a", "a.gif")]} activeId="a" onActiveIdChange={vi.fn()} onClose={vi.fn()} onToggleFavorite={onToggleFavorite} onTrash={onTrash} />);
  const dialog = screen.getByRole("dialog", { name: "a.gif" });

  fireEvent.keyDown(dialog, { key: "f" });
  expect(onToggleFavorite).toHaveBeenCalledWith(expect.objectContaining({ id: "a" }));
  fireEvent.keyDown(dialog, { key: "Delete" });
  expect(onTrash).toHaveBeenCalledWith(expect.objectContaining({ id: "a" }));
  fireEvent.click(screen.getByRole("button", { name: "좋아요" }));
  expect(onToggleFavorite).toHaveBeenCalledTimes(2);
  fireEvent.click(screen.getByRole("button", { name: "휴지통으로" }));
  expect(onTrash).toHaveBeenCalledTimes(2);
});

it("hides library management actions when handlers are absent", () => {
  render(<AssetViewer items={[asset("a", "a.gif")]} activeId="a" onActiveIdChange={vi.fn()} onClose={vi.fn()} />);

  expect(screen.queryByRole("button", { name: "좋아요" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "휴지통으로" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "캐릭터" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "앨범" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "이동" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "출처 열기" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "정보" })).not.toBeInTheDocument();
});

it("loops a video in the viewer (user 2026-10-06)", () => {
  render(<AssetViewer items={[videoAsset("video", "video.webm")]} activeId="video" onActiveIdChange={vi.fn()} onClose={vi.fn()} />);
  expect(document.querySelector("video")).toHaveProperty("loop", true);
});

it("ignores viewer shortcuts while typing in the info dock", async () => {
  const user = userEvent.setup();
  const onToggleFavorite = vi.fn();
  const onTrash = vi.fn();
  const onActiveIdChange = vi.fn();
  render(<AssetViewer items={[asset("a", "a.png"), asset("b", "b.png")]} activeId="a" onActiveIdChange={onActiveIdChange} onClose={vi.fn()} onToggleFavorite={onToggleFavorite} onTrash={onTrash}
    renderInfo={() => <input aria-label="정보 편집" />} />);
  await user.click(screen.getByRole("button", { name: "정보" }));
  await user.type(screen.getByRole("textbox", { name: "정보 편집" }), "fi{ArrowRight}{Delete}");
  expect(onToggleFavorite).not.toHaveBeenCalled();
  expect(onTrash).not.toHaveBeenCalled();
  expect(onActiveIdChange).not.toHaveBeenCalled();
  expect(screen.getByRole("complementary", { name: "자산 정보" })).toBeInTheDocument();
});

it("zooms an image with Ctrl+wheel without paging, and Ctrl+0 resets", () => {
  const onActiveIdChange = vi.fn();
  render(<AssetViewer items={[asset("a", "a.png"), asset("b", "b.png")]} activeId="a" onActiveIdChange={onActiveIdChange} onClose={vi.fn()} />);
  const stage = document.querySelector(".asset-viewer__stage")!;
  const zoomIn = new WheelEvent("wheel", { deltaY: -200, ctrlKey: true, bubbles: true, cancelable: true });
  act(() => { stage.dispatchEvent(zoomIn); });
  expect(zoomIn.defaultPrevented).toBe(true);
  expect(onActiveIdChange).not.toHaveBeenCalled();
  expect(screen.getByRole("img", { name: "a.png" }).style.transform).toMatch(/scale\(1\.4/);
  expect(stage).toHaveAttribute("data-zoomed", "true");
  fireEvent.keyDown(screen.getByRole("dialog"), { key: "0", ctrlKey: true });
  expect(screen.getByRole("img", { name: "a.png" }).style.transform).toBe("");
});

it("keeps the visible image until the next asset has loaded and decoded in its own element", async () => {
  let finishDecode!: () => void;
  // jsdom has no HTMLImageElement.decode; install one for this test only.
  Object.defineProperty(HTMLImageElement.prototype, "decode", { configurable: true, value: () => new Promise<void>((resolve) => { finishDecode = resolve; }) });
  onTestFinished(() => { delete (HTMLImageElement.prototype as { decode?: unknown }).decode; });
  const first = asset("a", "a.png");
  const second = asset("b", "b.png");
  const { rerender, container } = render(<AssetViewer items={[first, second]} activeId="a" onActiveIdChange={vi.fn()} onClose={vi.fn()} />);

  rerender(<AssetViewer items={[first, second]} activeId="b" onActiveIdChange={vi.fn()} onClose={vi.fn()} />);
  expect(screen.getByRole("img", { name: "a.png" })).toHaveAttribute("src", "http://lakomics.localhost/asset/a");
  const loading = container.ownerDocument.querySelector<HTMLImageElement>('img.asset-viewer__media[data-stable-image-loading]')!;
  expect(loading).toHaveAttribute("src", "http://lakomics.localhost/asset/b");
  expect(loading.style.visibility).toBe("hidden");
  expect(loading.style.position).toBe("absolute");

  fireEvent.load(loading);
  expect(screen.getByRole("img", { name: "a.png" })).toBeVisible();
  await act(async () => finishDecode());
  // The element that loaded the image is the one shown; no second fetch through a src swap.
  expect(screen.getByRole("img", { name: "b.png" })).toBe(loading);
  expect(loading).not.toHaveAttribute("data-stable-image-loading");
  expect(loading.style.visibility).toBe("");
});

it("keeps the painted image and reports a failed replacement without a blank state", async () => {
  const items = [asset("a", "a.png"), asset("b", "b.png"), asset("c", "c.png")];
  const { rerender, container } = render(<AssetViewer items={items} activeId="a" onActiveIdChange={vi.fn()} onClose={vi.fn()} />);
  expect(screen.getByRole("img", { name: "a.png" })).toBeInTheDocument();

  rerender(<AssetViewer items={items} activeId="b" onActiveIdChange={vi.fn()} onClose={vi.fn()} />);
  fireEvent.error(container.ownerDocument.querySelector<HTMLImageElement>('img.asset-viewer__media[data-stable-image-loading]')!);
  await waitFor(() => expect(screen.getByText(/이미지를 불러오지 못했습니다/)).toBeVisible());
  expect(screen.queryByRole("img", { name: "a.png" })).toBeInTheDocument();

  rerender(<AssetViewer items={items} activeId="c" onActiveIdChange={vi.fn()} onClose={vi.fn()} />);
  await act(async () => fireEvent.load(document.querySelector('img.asset-viewer__media[data-stable-image-loading]')!));
  await waitFor(() => expect(screen.getByRole("img", { name: "c.png" })).toBeInTheDocument());
  expect(screen.queryByText("이미지를 불러오지 못했습니다")).not.toBeInTheDocument();
});

it("keeps Left/Right as previous/next for a video hidden by privacy mode", () => {
  const onActiveIdChange = vi.fn();
  render(<AssetViewer items={[asset("a", "a.png"), videoAsset("v", "v.webm")]} activeId="v" onActiveIdChange={onActiveIdChange} onClose={vi.fn()} privacyMode />);

  fireEvent.keyDown(screen.getByRole("dialog"), { key: "ArrowLeft" });

  expect(onActiveIdChange).toHaveBeenCalledWith("a");
});

function asset(id: string, originalName: string): AssetSummary {
  return { id, title: null, originalName, byteSize: 1, width: 200, height: 100, collectedAt: "2026-08-09T00:00:00Z", favorite: false, sourceUrl: null, sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null, importBatchId: null, originalModifiedAt: null, media: { kind: "image" } };
}

function videoAsset(id: string, originalName: string): AssetSummary {
  return { ...asset(id, originalName), media: { kind: "video", durationMs: 60_000, preparationState: "ready", scrubFrameCount: 6 } };
}

const imageTextFixture: AssetImageText = { digest: "first", lines: [
  { original: "ねえ", korean: "있잖아", box: { x0: 100, y0: 200, x1: 300, y1: 400 } },
  { original: "はい", korean: "응", box: { x0: 600, y0: 700, x1: 800, y1: 900 } },
] };

function textViewer(gateway: LibraryGateway, activeId: string | null = "a", extra = {}) {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(600);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(300);
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(600);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(400);
  return <LibraryProvider gateway={gateway}><AssetViewer items={[asset("a", "a.png"), asset("b", "b.png"), videoAsset("v", "v.mp4")]} activeId={activeId} onActiveIdChange={vi.fn()} onClose={vi.fn()} renderInfo={item => <AssetInfoPanel assets={[item]} preview={false} />} {...extra} /></LibraryProvider>;
}

it.each(["Escape", "감상 화면 닫기"])("hides all translation overlays as soon as %s starts the viewer exit", async (trigger) => {
  const style = document.createElement("style");
  style.textContent = readFileSync("src/shared/viewer/image-text.css", "utf8").replace(/@import[^;]+;/g, "");
  document.head.append(style);
  onTestFinished(() => style.remove());
  const descriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "animate");
  const animations: Animation[] = [];
  Object.defineProperty(HTMLElement.prototype, "animate", { configurable: true, value: vi.fn(() => {
    const animation = { cancel: vi.fn(), onfinish: null } as unknown as Animation;
    animations.push(animation);
    return animation;
  }) });
  onTestFinished(() => {
    if (descriptor) Object.defineProperty(HTMLElement.prototype, "animate", descriptor);
    else delete (HTMLElement.prototype as { animate?: unknown }).animate;
  });
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  const gateway = { assetImageText: vi.fn().mockResolvedValue({ ...imageTextFixture, lines: [
    ...imageTextFixture.lines, { original: "保存", korean: "위치 없는 문장" },
  ] }) } as unknown as LibraryGateway;
  const onClose = vi.fn();
  render(textViewer(gateway, "a", { onClose }));
  fireEvent.click(await screen.findByRole("button", { name: "번역" }));
  fireEvent.click(screen.getByRole("button", { name: "정보 닫기" }));
  const notes = screen.getByRole("group", { name: "이미지 글자 번역" });
  const unpositioned = screen.getByRole("region", { name: "위치 없는 번역" });
  fireEvent.click(screen.getByRole("button", { name: "1번 대사" }));
  const card = screen.getByRole("region", { name: "대사 번역" });
  expect(notes).toBeVisible();
  expect(unpositioned).toBeVisible();
  expect(card).toBeVisible();
  if (trigger === "Escape") {
    const user = userEvent.setup();
    await user.keyboard("{Escape}");
    expect(card).not.toBeInTheDocument();
    expect(notes).toBeVisible();
    expect(onClose).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
  } else fireEvent.click(screen.getByRole("button", { name: trigger }));
  expect(document.querySelector(".asset-viewer")).toHaveAttribute("data-viewer-closing", "true");
  expect(getComputedStyle(notes).display).toBe("none");
  expect(getComputedStyle(unpositioned).display).toBe("none");
  expect(card).not.toBeVisible();
  expect(onClose).not.toHaveBeenCalled();
  // Keep the exit pending: notes must disappear before the media animation finishes.
  act(() => animations.find(animation => animation.onfinish)?.onfinish?.(new Event("finish") as AnimationPlaybackEvent));
  expect(onClose).toHaveBeenCalledOnce();
});

it("shows saved translations without boxes in the viewer without requiring the information dock", async () => {
  // Four of the six production payloads have only original/korean strings (no box key).
  const text: AssetImageText = { digest: "legacy-unpositioned", lines: Array.from({length: 10}, (_, i) => ({
    original: `保存された文章 ${i + 1}`, korean: `저장된 번역 문장 ${i + 1}`,
  })) };
  const gateway = { assetImageText: vi.fn().mockResolvedValue(text) } as unknown as LibraryGateway;
  render(textViewer(gateway, "a", {renderInfo: undefined}));
  const toggle = await screen.findByRole("button", {name: "번역"});
  fireEvent.click(toggle);
  expect(toggle).toHaveAttribute("aria-pressed", "true");
  const translations = screen.getByRole("region", {name: "위치 없는 번역"});
  expect(within(translations).getAllByRole("button")).toHaveLength(10);
  expect(translations).toHaveTextContent("저장된 번역 문장 10");
  expect(screen.queryByRole("complementary")).toBeNull();
  fireEvent.click(toggle);
  expect(screen.queryByRole("region", {name: "위치 없는 번역"})).toBeNull();
});

it("does not expose translations on an NSFW cover", async () => {
  const { PrivacyProvider } = await import("../privacy/PrivacyContext");
  const gateway = { assetImageText: vi.fn().mockResolvedValue(imageTextFixture) } as unknown as LibraryGateway;
  const explicit = { ...asset("e", "explicit.png"), contentRating: "e" as const };
  render(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()} nsfwFilter><LibraryProvider gateway={gateway}><AssetViewer items={[explicit]} activeId="e" onActiveIdChange={vi.fn()} onClose={vi.fn()} renderInfo={item => <AssetInfoPanel assets={[item]} preview={false} />} /></LibraryProvider></PrivacyProvider>);
  fireEvent.click(screen.getByRole("button", { name: "정보" }));
  expect(gateway.assetImageText).not.toHaveBeenCalled();
  expect(document.querySelector(".image-text-section, .image-text-notes")).toBeNull();
});

it.each([{ activeId: "v" }, { privacyMode: true }])("videos/privacy have no translation UI or requests (%j)", async props => {
  const gateway = { assetImageText: vi.fn().mockResolvedValue(imageTextFixture) } as unknown as LibraryGateway;
  render(textViewer(gateway, "a", props));
  fireEvent.click(screen.getByRole("button", { name: "정보" }));
  expect(gateway.assetImageText).not.toHaveBeenCalled();
  expect(screen.queryByRole("button", { name: "번역" })).toBeNull();
  expect(document.querySelector(".image-text-section, .image-text-notes")).toBeNull();
});

it('NSFW viewer and filmstrip use each rating and never preload the masked neighbour',async()=>{
  const {PrivacyProvider}=await import('../privacy/PrivacyContext');
  const items=[{...asset('e','explicit.png'),contentRating:'e' as const},{...asset('g','safe.png'),contentRating:'g' as const},asset('u','unknown.png')];
  const draw=(activeId:string,privacy=false)=><PrivacyProvider privacyMode={privacy} setPrivacyMode={vi.fn()} nsfwFilter><AssetViewer items={items} activeId={activeId} onActiveIdChange={vi.fn()} onClose={vi.fn()}/></PrivacyProvider>;
  const {rerender}=render(draw('e'));
  expect(document.querySelector('.asset-viewer__media-surface img')).toBeNull();
  expect([...document.querySelectorAll('img[src]')].every(img=>img.getAttribute('src')?.includes('/thumbnail/g'))).toBe(true);
  rerender(draw('g'));expect(document.querySelector('.asset-viewer__media-surface img')).toHaveAttribute('src','http://lakomics.localhost/asset/g');
  fireEvent.load(document.querySelector('.asset-viewer__media-surface img')!);
  expect(document.querySelector('img[src*="/asset/e"]')).toBeNull();
  rerender(draw('g',true));expect(document.querySelector('img[src]')).toBeNull();
});

it("offers 이 프레임을 썸네일로 on a video and passes the current playback time", async () => {
  const onSetVideoThumbnail = vi.fn();
  const items = [videoAsset("video", "video.webm"), asset("b", "b.png")];
  const { container, rerender } = render(<AssetViewer items={items} activeId="video" onActiveIdChange={vi.fn()} onClose={vi.fn()} onSetVideoThumbnail={onSetVideoThumbnail} />);
  const video = container.ownerDocument.querySelector("video")!;
  Object.defineProperty(video, "currentTime", { configurable: true, writable: true, value: 12.3456 });
  fireEvent.contextMenu(container.ownerDocument.querySelector("[data-viewer-media]")!);
  await userEvent.click(await screen.findByRole("menuitem", { name: "이 프레임을 썸네일로" }));
  expect(onSetVideoThumbnail).toHaveBeenCalledWith(items[0], 12_346);

  // Images, privacy mode and hosts without the handler get no menu.
  for (const props of [{ activeId: "b" }, { privacyMode: true }, { onSetVideoThumbnail: undefined }]) {
    rerender(<AssetViewer items={items} activeId="video" onActiveIdChange={vi.fn()} onClose={vi.fn()} onSetVideoThumbnail={onSetVideoThumbnail} {...props} />);
    const surface = container.ownerDocument.querySelector("[data-viewer-media]");
    if (surface) fireEvent.contextMenu(surface);
    expect(screen.queryByRole("menuitem", { name: "이 프레임을 썸네일로" })).not.toBeInTheDocument();
  }
});
