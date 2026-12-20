import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { CollectionSummary, LibraryGateway, MangaDexWorkPreview } from "../library/types";
import { MangaDexImportDialog } from "./MangaDexImportDialog";

afterEach(() => { cleanup(); vi.useRealTimers(); });

const preview: MangaDexWorkPreview = {
  mangaId: "manga-1",
  proposedTitle: "던전밥",
  alternateTitles: ["Delicious in Dungeon"],
  author: "쿠이 료코",
  year: 2014,
  status: "completed",
  genres: "판타지, 코미디",
  overview: "던전에서 식재료를 구하는 모험 이야기",
  covers: [
    { coverId: "cover-1", fileName: "cover-1.jpg", volume: "1", language: "ja" },
    { coverId: "cover-2", fileName: "cover-2.jpg", volume: "2", language: "ja" },
  ],
};

const collection = {
  id: "collection-1",
  name: "던전밥",
  type: "manga",
} as CollectionSummary;

function renderDialog(target: { kind: "new" } | { kind: "existing"; collection: CollectionSummary } = { kind: "new" }) {
  const gateway = {
    searchMangaDex: vi.fn().mockResolvedValue([{
      mangaId: "manga-1",
      title: "던전밥",
      alternateTitles: ["Delicious in Dungeon"],
      author: "쿠이 료코",
      year: 2014,
      status: "completed",
      primaryCoverFileName: "cover-1.jpg",
    }]),
    previewMangaDex: vi.fn().mockResolvedValue(preview),
    applyMangaDex: vi.fn().mockResolvedValue(collection),
  } as unknown as LibraryGateway;
  const onApplied = vi.fn().mockResolvedValue(undefined);

  const onClose = vi.fn();
  const view = render(
    <LibraryProvider gateway={gateway}>
      <MangaDexImportDialog open target={target} onClose={onClose} onApplied={onApplied} />
    </LibraryProvider>,
  );
  return { gateway, onApplied, onClose, ...view };
}

describe("MangaDexImportDialog", () => {
  it("selects a text result and creates without requesting or choosing a cover", async () => {
    const user = userEvent.setup();
    const { gateway, onApplied } = renderDialog();

    await user.type(screen.getByRole("searchbox", { name: "만화 검색" }), "  던전밥  ");
    await user.click(screen.getByRole("button", { name: "검색" }));
    expect(gateway.searchMangaDex).toHaveBeenCalledWith("던전밥");

    const result = await screen.findByRole("button", { name: /던전밥/ });
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    await user.click(result);

    expect(gateway.previewMangaDex).not.toHaveBeenCalled();
    expect(result).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    const apply = screen.getByRole("button", { name: "작품 만들기" });
    expect(apply).toBeEnabled();
    await user.click(apply);

    await waitFor(() => expect(gateway.applyMangaDex).toHaveBeenCalledWith({
      target: { kind: "new", name: "던전밥" },
      mangaId: "manga-1",
      title: "던전밥",
    }));
    expect(onApplied).toHaveBeenCalledWith(collection);
  });

});

async function selectExisting() {
  const user = userEvent.setup();
  const rendered = renderDialog({kind: "existing", collection});
  await user.type(screen.getByRole("searchbox", {name: "만화 검색"}), "던전밥");
  await user.click(screen.getByRole("button", {name: "검색"}));
  await user.click(await screen.findByRole("button", {name: /던전밥/}));
  return {user, ...rendered};
}

it("keeps pending open and confirms only after the pulled collection arrives", async () => {
  const {user, gateway, onApplied, onClose} = await selectExisting();
  vi.mocked(gateway.applyMangaDex).mockResolvedValueOnce({outcome: 'pending', message: null});
  await user.click(screen.getByRole('button', {name: '연결'}));
  expect(await screen.findByText('연결 대기 · 서버에서 처리 중')).toBeInTheDocument();
  expect(onApplied).not.toHaveBeenCalled();
  expect(onClose).not.toHaveBeenCalled();
  vi.mocked(gateway.applyMangaDex).mockResolvedValueOnce({outcome: 'applied', message: null, collection});
  await user.click(screen.getByRole('button', {name: '연결 상태 확인'}));
  await waitFor(() => expect(onApplied).toHaveBeenCalledWith(collection));
  expect(onClose).toHaveBeenCalledTimes(1);
});

it('does not confirm applied without a confirmed collection', async () => {
  const {user, gateway, onApplied} = await selectExisting();
  vi.mocked(gateway.applyMangaDex).mockResolvedValueOnce({outcome: 'applied', message: null});
  await user.click(screen.getByRole('button', {name: '연결'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('연결된 작품 정보를 확인하지 못했습니다.');
  expect(onApplied).not.toHaveBeenCalled();
});

async function prepareRecheck() {
  const rendered = await selectExisting();
  return { ...rendered, apply: vi.mocked(rendered.gateway.applyMangaDex) };
}

async function startPending(apply: Awaited<ReturnType<typeof prepareRecheck>>["apply"]) {
  vi.useFakeTimers();
  apply.mockResolvedValue({ outcome: 'pending', message: null });
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: '연결' })); });
  expect(screen.getByText('연결 대기 · 서버에서 처리 중')).toBeInTheDocument();
}

async function advanceRecheck(milliseconds: number) {
  await act(async () => { await vi.advanceTimersByTimeAsync(milliseconds); });
}

describe('pending bind rechecks', () => {
  it('stops scheduled checks on unmount', async () => {
    const { apply, unmount, onApplied } = await prepareRecheck();
    await startPending(apply);
    unmount();
    await advanceRecheck(120_000);
    expect(apply).toHaveBeenCalledTimes(1);
    expect(onApplied).not.toHaveBeenCalled();
  });

  it('stops on cancel even before the parent removes the dialog', async () => {
    const { apply, onClose } = await prepareRecheck();
    await startPending(apply);
    fireEvent.click(screen.getByRole('button', { name: '취소' }));
    await advanceRecheck(120_000);
    expect(apply).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

});
