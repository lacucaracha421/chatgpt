import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { LibraryGateway, SomiPost, SomiStatus } from "../library/types";
import { SomiBrowser } from "./SomiBrowser";

vi.mock("./PageViewer", () => ({ PageViewer: (props: { title: string; initialPage: number; pageUrls: string[]; bookmark?: { bookmarked: boolean; onToggle(): void }; onClose(): void; onPageChange(page: number): void; onRetryPage(): Promise<void> }) =>
  <div role="dialog" aria-label={props.title}>
    <span>읽던 페이지 {props.initialPage}</span><span>{props.pageUrls.join(",")}</span>
    <button onClick={() => props.onPageChange(4)}>다음 페이지</button>
    <button onClick={() => void props.onRetryPage()}>이미지 다시 시도</button>
    <button onClick={props.onClose}>뷰어 닫기</button>
    <button onClick={props.bookmark?.onToggle}>{props.bookmark?.bookmarked ? "뷰어 북마크 해제" : "뷰어 북마크"}</button>
  </div> }));
afterEach(() => { cleanup(); vi.useRealTimers(); });
const loggedOut: SomiStatus = { loggedIn: false, handle: null, displayName: null, collected: 0, total: null, complete: false, syncing: false };
const loggedIn: SomiStatus = { ...loggedOut, loggedIn: true, handle: "reader", displayName: "독자", collected: 1, total: 1, complete: true };
const post: SomiPost = { bookmarked: false, id: "post", seconds: 1, nanos: 0, title: "소미 작품", writerHandle: "writer", writerName: "작가", views: 100, votes: 12, comments: 3, coverKey: null, cover: null, pages: null };
function setup(status = loggedOut, bookmarked = false) {
  const gateway = {
    somiStatus: vi.fn().mockResolvedValue(status), somiOpenLogin: vi.fn().mockResolvedValue(undefined), somiLogout: vi.fn().mockResolvedValue(undefined),
    somiSyncNow: vi.fn().mockResolvedValue(undefined),
    somiSearch: vi.fn().mockResolvedValue({ items: [post], total: 1 }),
    somiOpenPost: vi.fn().mockResolvedValue({ title: post.title, writer: post.writerName, pageUrls: ["https://gimel.mittere.io/page"], initialPage: 3 }),
    somiFillCovers: vi.fn<(ids: string[]) => Promise<{ id: string; cover: string }[]>>().mockResolvedValue([]),
    somiToggleBookmark: vi.fn().mockResolvedValue(true),
    somiSavePage: vi.fn().mockResolvedValue(undefined),
  };
  const onReady = vi.fn(), onSourceChange = vi.fn();
  const view = render(<LibraryProvider gateway={gateway as unknown as LibraryGateway}><SomiBrowser active requested bookmarked={bookmarked} onReady={onReady} onSourceChange={onSourceChange} /></LibraryProvider>);
  return { ...view, gateway, onReady, onSourceChange };
}
it("bookmarks instantly without opening and shares the toggle with the viewer", async () => {
  const { gateway } = setup(loggedIn);
  const card = await screen.findByRole("button", { name: "소미 작품 읽기" });
  let finish!: (value: boolean) => void;
  gateway.somiToggleBookmark.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  await userEvent.click(screen.getByRole("button", { name: "소미 작품 북마크" }));
  expect(screen.getByRole("button", { name: "소미 작품 북마크 해제" })).toHaveAttribute("aria-pressed", "true");
  expect(gateway.somiOpenPost).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "소미 작품 읽기" })).toBe(card);
  await act(async () => finish(true));
  await userEvent.click(card);
  gateway.somiToggleBookmark.mockResolvedValueOnce(false);
  await userEvent.click(await screen.findByRole("button", { name: "뷰어 북마크 해제" }));
  expect(await screen.findByRole("button", { name: "소미 작품 북마크" })).toHaveAttribute("aria-pressed", "false");
  expect(gateway.somiToggleBookmark).toHaveBeenCalledTimes(2);
  expect(gateway.somiOpenPost).toHaveBeenCalledOnce();
});
it("ignores a bookmark reply after returning to the mounted board before it is ready", async () => {
  const { gateway, rerender, onReady, onSourceChange } = setup(loggedIn);
  const board = await screen.findByRole("button", { name: "소미 작품 읽기" });
  let finish!: (value: { items: SomiPost[]; total: number }) => void;
  gateway.somiSearch.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  const show = (bookmarked: boolean) => rerender(<LibraryProvider gateway={gateway as unknown as LibraryGateway}>
    <SomiBrowser active requested bookmarked={bookmarked} onReady={onReady} onSourceChange={onSourceChange} />
  </LibraryProvider>);
  show(true);
  await waitFor(() => expect(gateway.somiSearch).toHaveBeenLastCalledWith("", "added", 1, null, true));
  expect(board).toBeVisible(); expect(board).toBeDisabled();
  show(false);
  expect(board).toBeEnabled();
  await act(async () => finish({ items: [{ ...post, title: "늦은 북마크" }], total: 1 }));
  expect(screen.getByRole("button", { name: "소미 작품 읽기" })).toBe(board);
  expect(screen.queryByText("늦은 북마크")).not.toBeInTheDocument();
});
it("keeps the held list on an offline status failure", async () => {
  const { gateway } = setup(loggedIn);
  await screen.findByRole("button", { name: "소미 작품 읽기" });
  gateway.somiStatus.mockRejectedValueOnce(new Error("offline"));
  fireEvent(window, new Event("focus"));
  await act(async () => {});
  expect(screen.getByRole("button", { name: "소미 작품 읽기" })).toBeVisible();
  expect(screen.queryByText("코네 로그인이 필요합니다")).not.toBeInTheDocument();
});
it("opens bookmarks in the existing reader, restores and saves the page, and retries through open-post", async () => {
  const { gateway } = setup(loggedIn, true);
  await userEvent.click(await screen.findByRole("button", { name: "소미 작품 읽기" }));
  expect(await screen.findByRole("dialog", { name: "소미 작품" })).toHaveTextContent("읽던 페이지 3");
  expect(gateway.somiOpenPost).toHaveBeenCalledWith("post");
  await userEvent.click(screen.getByRole("button", { name: "다음 페이지" }));
  expect(gateway.somiSavePage).toHaveBeenCalledWith("post", 4);
  await userEvent.click(screen.getByRole("button", { name: "이미지 다시 시도" }));
  expect(gateway.somiOpenPost).toHaveBeenCalledTimes(2);
});
it("clears cards immediately on logout and ignores an outstanding list answer", async () => {
  const { gateway } = setup(loggedIn);
  await screen.findByRole("button", { name: "소미 작품 읽기" });
  let finishList!: (value: { items: SomiPost[]; total: number }) => void;
  gateway.somiSearch.mockImplementationOnce(() => new Promise(resolve => { finishList = resolve; }));
  await userEvent.click(screen.getByRole("button", { name: "보기" }));
  await userEvent.click(screen.getByRole("menuitemradio", { name: "조회순" }));
  let finish!: (value: unknown) => void;
  gateway.somiLogout.mockImplementation(() => new Promise(resolve => { finish = resolve; }));
  await userEvent.click(screen.getByRole("button", { name: "소미 더보기" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "로그아웃" }));
  expect(screen.queryByRole("button", { name: "소미 작품 읽기" })).not.toBeInTheDocument();
  expect(screen.getByText("코네 로그인이 필요합니다")).toBeVisible();
  gateway.somiStatus.mockResolvedValue(loggedOut);
  await act(async () => finish(undefined));
  await act(async () => finishList({ items: [post], total: 1 }));
  expect(screen.queryByRole("button", { name: "소미 작품 읽기" })).not.toBeInTheDocument();
});
it("removes gone posts from the board in place and marks gone bookmarks without filling their covers", async () => {
  const other: SomiPost = { ...post, id: "kept", title: "남은 작품" };
  const { gateway, rerender, onReady, onSourceChange } = setup(loggedIn);
  gateway.somiSearch.mockResolvedValueOnce({ items: [post, other], total: 2 });
  await screen.findByRole("button", { name: "소미 작품 읽기" });
  gateway.somiOpenPost.mockRejectedValueOnce(new Error("SOMI_POST_GONE"));
  await userEvent.click(screen.getByRole("button", { name: "소미 작품 읽기" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "소미 작품 읽기" })).not.toBeInTheDocument());
  expect(screen.getByRole("button", { name: "남은 작품 읽기" })).toBeVisible();

  gateway.somiSearch.mockResolvedValueOnce({ items: [{ ...post, bookmarked: true, gone: true, coverKey: "ab".repeat(32) }], total: 1 });
  rerender(<LibraryProvider gateway={gateway as unknown as LibraryGateway}><SomiBrowser active requested bookmarked onReady={onReady} onSourceChange={onSourceChange} /></LibraryProvider>);
  expect(await screen.findByRole("button", { name: "소미 작품 (삭제됨)" })).toBeVisible();
  expect(screen.getByText("삭제됨")).toBeVisible();
  expect(screen.getByText("× 소미 작품")).toBeVisible();
  expect(gateway.somiFillCovers).not.toHaveBeenCalled();
});
