import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { KakaoSeriesCandidate, LibraryGateway } from "../library/types";
import { KakaoConnectDialog } from "./KakaoConnectDialog";
import { MAX_KAKAO_GROUPS } from "./kakaoGroupLimit";

afterEach(() => { cleanup(); vi.useRealTimers(); });

it('keeps a server-pending selection separate from confirmed completion and checks the same choice again', async () => {
  const user = userEvent.setup();
  const applyKakao = vi.fn().mockResolvedValueOnce({outcome: 'pending', message: null}).mockResolvedValueOnce({outcome: 'applied', message: null});
  const {onApplied, onClose} = renderDialog({applyKakao});
  await user.click(screen.getByRole('button', {name: '검색'}));
  await user.click(await screen.findByRole('button', {name: /던전밥.*쿠이 료코/}));
  await user.click(screen.getByRole('button', {name: '연결'}));
  expect(await screen.findByText('연결 대기 · 서버에서 처리 중')).toBeInTheDocument();
  expect(onApplied).not.toHaveBeenCalled(); expect(onClose).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', {name: '연결 상태 확인'}));
  expect(applyKakao.mock.calls[0][0]).toEqual(applyKakao.mock.calls[1][0]);
  expect(onApplied).toHaveBeenCalledWith({outcome: 'applied', message: null});
});

it('shows a server failure and allows a new deliberate request', async () => {
  const user = userEvent.setup();
  const applyKakao = vi.fn().mockResolvedValue({outcome: 'failed', message: '연결이 바뀌었습니다. 다시 선택해 주세요.'});
  const {onApplied, onClose} = renderDialog({applyKakao});
  await user.click(screen.getByRole('button', {name: '검색'}));
  await user.click(await screen.findByRole('button', {name: /던전밥.*쿠이 료코/}));
  await user.click(screen.getByRole('button', {name: '연결'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('연결이 바뀌었습니다. 다시 선택해 주세요.');
  expect(onApplied).not.toHaveBeenCalled(); expect(onClose).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', {name: '다시 시도'}));
  expect(applyKakao).toHaveBeenCalledTimes(2);
});

const candidates: KakaoSeriesCandidate[] = [{
  anchorItemId: "item-1",
  groupFingerprint: "fingerprint-a",
  title: "던전밥",
  author: "쿠이 료코",
  publisher: "소미미디어",
  volumes: [
    { volumeNumber: 1, providerItemId: "item-1", title: "던전밥 1권", publicationDate: "2015-07-01", isbn13: "9781" },
    { volumeNumber: 3, providerItemId: "item-3", title: "던전밥 3권", publicationDate: null, isbn13: null },
  ],
  ignoredCount: 2,
}];

function renderDialog(overrides: Partial<LibraryGateway> = {}) {
  const gateway = {
    searchKakao: vi.fn().mockResolvedValue(candidates),
    applyKakao: vi.fn().mockResolvedValue({ added: 2, updated: 0, unchanged: 0, ignored: 2 }),
    ...overrides,
  } as unknown as LibraryGateway;
  const onClose = vi.fn();
  const onApplied = vi.fn().mockResolvedValue(undefined);
  const view = render(
    <LibraryProvider gateway={gateway}>
      <KakaoConnectDialog
        open
        collectionId="collection-1"
        initialQuery="던전밥"
        onClose={onClose}
        onApplied={onApplied}
      />
    </LibraryProvider>,
  );
  return { gateway, onClose, onApplied, ...view };
}

describe("KakaoConnectDialog", () => {
  it("checks several groups Kakao split from one series and applies them together", async () => {
    const user = userEvent.setup();
    const split: KakaoSeriesCandidate[] = [
      {
        anchorItemId: "isbn13:0010", groupFingerprint: "fingerprint-somi", title: "찍히지 않습니다",
        author: "코노시마 루카", publisher: "소미미디어", ignoredCount: 0,
        volumes: [1, 2, 3, 4, 5, 6].map((n) => ({ volumeNumber: n, providerItemId: `isbn13:00${n}0`, title: `찍히지 않습니다 ${n}`, publicationDate: null, isbn13: null })),
      },
      {
        anchorItemId: "isbn13:1150", groupFingerprint: "fingerprint-s", title: "찍히지 않습니다",
        author: "코노시마 루카", publisher: "S코믹스", ignoredCount: 1,
        volumes: [{ volumeNumber: 7, providerItemId: "isbn13:1150", title: "찍히지 않습니다 7", publicationDate: "2026-07-22", isbn13: "1150" }],
      },
    ];
    const { gateway } = renderDialog({ searchKakao: vi.fn().mockResolvedValue(split) });
    await user.click(screen.getByRole("button", { name: "검색" }));

    // A row click picks only that group.
    await user.click(await screen.findByRole("button", { name: /S코믹스/ }));
    expect(screen.getByRole("checkbox", { name: "찍히지 않습니다 7권 함께 연결" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "찍히지 않습니다 1–6권 함께 연결" })).not.toBeChecked();
    expect(screen.getByRole("button", { name: "연결" })).toBeEnabled();

    // The checkbox adds the earlier volumes' group; both previews and the count show.
    await user.click(screen.getByRole("checkbox", { name: "찍히지 않습니다 1–6권 함께 연결" }));
    expect(screen.getByText("찍히지 않습니다 1")).toBeInTheDocument();
    expect(screen.getByText("찍히지 않습니다 7")).toBeInTheDocument();
    expect(screen.getByText(/시리즈 2개를 함께 연결합니다/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "2개 연결" }));

    expect(gateway.applyKakao).toHaveBeenCalledWith({
      collectionId: "collection-1",
      query: "던전밥",
      groups: [
        { anchorItemId: "isbn13:0010", groupFingerprint: "fingerprint-somi" },
        { anchorItemId: "isbn13:1150", groupFingerprint: "fingerprint-s" },
      ],
    });
  });

  describe("multi-select on the row title", () => {
    const series = (count: number): KakaoSeriesCandidate[] => Array.from({ length: count }, (_, index) => ({
      anchorItemId: `isbn13:${index + 1}`, groupFingerprint: `fp-${index + 1}`, title: `리브네스 ${index + 1}`,
      author: "작가", publisher: "리브네스", ignoredCount: 0,
      volumes: [{ volumeNumber: 1, providerItemId: `isbn13:${index + 1}`, title: `리브네스 ${index + 1} 1권`, publicationDate: null, isbn13: null }],
    }));
    const box = (n: number) => screen.getByRole("checkbox", { name: `리브네스 ${n} 1권 함께 연결` });
    const title = (n: number) => within(screen.getByLabelText("카카오 검색 결과")).getByText(`리브네스 ${n}`, { selector: "strong" }).closest("button") as HTMLButtonElement;
    async function open(count: number) {
      const user = userEvent.setup();
      const view = renderDialog({ searchKakao: vi.fn().mockResolvedValue(series(count)) });
      await user.click(screen.getByRole("button", { name: "검색" }));
      await screen.findByRole("checkbox", { name: "리브네스 1 1권 함께 연결" });
      return { user, ...view };
    }

    it("never goes past the group limit and says so", async () => {
      const { user } = await open(MAX_KAKAO_GROUPS + 3);
      title(1).focus();
      await user.keyboard("{Control>}a{/Control}");
      expect(screen.getAllByRole("checkbox").filter((item) => (item as HTMLInputElement).checked)).toHaveLength(MAX_KAKAO_GROUPS);
      expect(screen.getByText(`한 번에 최대 ${MAX_KAKAO_GROUPS}개 시리즈까지 연결 가능`)).toBeInTheDocument();
      await user.keyboard("{Control>}");
      await user.click(title(MAX_KAKAO_GROUPS + 1));
      await user.keyboard("{/Control}");
      expect(box(MAX_KAKAO_GROUPS + 1)).not.toBeChecked();
      expect(screen.getByRole("button", { name: `${MAX_KAKAO_GROUPS}개 연결` })).toBeEnabled();
    });
  });

});

async function prepareRecheck() {
  const user = userEvent.setup();
  const rendered = renderDialog();
  await user.click(screen.getByRole("button", { name: "검색" }));
  await user.click(await screen.findByRole("button", { name: /던전밥.*쿠이 료코/ }));
  return { ...rendered, apply: vi.mocked(rendered.gateway.applyKakao) };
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

  it('replays every selected group and the submitted query', async () => {
    const user = userEvent.setup();
    const editions = [candidates[0], { ...candidates[0], anchorItemId: 'item-2', groupFingerprint: 'fingerprint-b', publisher: '다른 출판사' }];
    const { gateway, onApplied, onClose } = renderDialog({ searchKakao: vi.fn().mockResolvedValue(editions) });
    await user.click(screen.getByRole('button', { name: '검색' }));
    const choices = await screen.findAllByRole('checkbox', { name: '던전밥 1–3권 함께 연결' });
    await user.click(choices[0]);
    await user.click(choices[1]);
    const apply = vi.mocked(gateway.applyKakao);
    vi.useFakeTimers();
    apply.mockResolvedValueOnce({ outcome: 'pending', message: null }).mockResolvedValueOnce({ outcome: 'applied', message: null });
    await act(async () => { fireEvent.click(screen.getByRole('button', { name: '2개 연결' })); });
    fireEvent.change(screen.getByRole('searchbox', { name: '카카오 작품 검색' }), { target: { value: '다른 검색어' } });
    await advanceRecheck(1_500);
    const request = {
      collectionId: 'collection-1', query: '던전밥',
      groups: editions.map(({ anchorItemId, groupFingerprint }) => ({ anchorItemId, groupFingerprint })),
    };
    expect(apply.mock.calls.map(([argument]) => argument)).toEqual([request, request]);
    expect(onApplied).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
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
