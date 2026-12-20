import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { CollectionSummary, CreateCollection, UpdateCollection } from "../library/types";
import { CollectionEditDialog } from "./CollectionEditDialog";
import { COLLECTION_NAME_IN_TRASH } from "./collectionEditFields";

afterEach(cleanup);

it("offers to restore a rejected creation and closes after selecting the restored work", async () => {
  const user = userEvent.setup(), onClose = vi.fn(), onRestore = vi.fn().mockResolvedValue(undefined);
  render(<CollectionEditDialog open mode={{kind: "create", type: "av"}} onClose={onClose} onRestore={onRestore}
    onSubmit={vi.fn().mockRejectedValue({code: "collection_name_in_trash", message: COLLECTION_NAME_IN_TRASH})}/>);
  await user.type(screen.getByRole("textbox", {name: "이름"}), "SSIS-001");
  await user.click(screen.getByRole("button", {name: "저장"}));
  await user.click(await screen.findByRole("button", {name: "휴지통에서 복원"}));
  expect(onRestore).toHaveBeenCalledWith("av", "SSIS-001");
  expect(onClose).toHaveBeenCalledOnce();
});

it.each(["create", "edit"] as const)("shows the native trash-name conflict in the %s dialog and keeps the draft", async (kind) => {
  const user = userEvent.setup();
  const onClose = vi.fn();
  const onSubmit = vi.fn().mockRejectedValue({ code: "collection_name_in_trash", message: COLLECTION_NAME_IN_TRASH });
  render(<CollectionEditDialog open mode={kind === "create" ? { kind, type: "game" } : { kind, collection: collectionFixture }} onClose={onClose} onSubmit={onSubmit} />);
  const name = screen.getByRole("textbox", { name: "이름" });
  await user.clear(name);
  await user.type(name, "Reserved");
  await user.click(screen.getByRole("button", { name: "저장" }));
  expect(await screen.findByText(COLLECTION_NAME_IN_TRASH)).toBeTruthy();
  expect((name as HTMLInputElement).value).toBe("Reserved");
  expect(onClose).not.toHaveBeenCalled();
});

it("submits only fields owned by ordinary collection editing", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn(async (_input: CreateCollection | UpdateCollection) => undefined);
  const collection: CollectionSummary = {
    id: "work-1",
    name: "Provider title",
    description: "description",
    type: "manga",
    coverAssetId: null,
    selectedWorkArtworkId: null,
    selectedHeroArtworkId: null,
    selectedBackdropArtworkId: null,
    assetCount: 0,
    unreadReleaseCount: 0,
    year: 2024,
    originalTitle: null,
    runtimeMinutes: null,
    author: "Imported Author",
    developer: null,
    publisher: null,
    platforms: null,
    productionCompany: null,
    releaseDate: null,
    director: null,
    externalScore: 91,
    myScore: null,
    genres: "Fantasy",
    overview: "Imported overview",
    showcase: false,
    showcaseOrder: null,
    createdAt: "2026-08-20T00:00:00Z",
    updatedAt: "2026-08-20T00:00:00Z",
  };

  render(
    <CollectionEditDialog
      open
      mode={{ kind: "edit", collection }}
      onClose={vi.fn()}
      onSubmit={onSubmit}
    />,
  );

  const name = screen.getByRole("textbox", { name: "이름" });
  await user.clear(name);
  await user.type(name, "Renamed Work");
  await user.click(screen.getByRole("button", { name: "저장" }));

  expect(onSubmit).toHaveBeenCalledWith({
    name: "Renamed Work",
    description: "description",
    type: "manga",
    year: 2024,
    originalTitle: null,
    runtimeMinutes: null,
    author: "Imported Author",
    director: null,
    externalScore: 91,
    myScore: null,
    publisher: null,
    platforms: null,
    developer: null,
    productionCompany: null,
    releaseDate: null,
    personalBase: { myScore: null, description: "description" },
  });
});

it("saves the manga volume range and connection prompt setting", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn().mockResolvedValue(undefined);
  const onSubmitMangaSettings = vi.fn().mockResolvedValue(undefined);
  render(<CollectionEditDialog open mode={{ kind: "edit", collection: collectionFixture }} onClose={vi.fn()} onSubmit={onSubmit} onSubmitMangaSettings={onSubmitMangaSettings} />);

  await user.type(screen.getByRole("spinbutton", { name: "처음 권" }), "1");
  await user.type(screen.getByRole("spinbutton", { name: "마지막 권" }), "11");
  await user.click(screen.getByRole("checkbox", { name: "카카오 연결 안내 숨기기" }));
  await user.click(screen.getByRole("button", { name: "저장" }));

  expect(onSubmitMangaSettings).toHaveBeenCalledWith({ minVolume: 1, maxVolume: 11, hideConnectionPrompt: true, restartNumbering: false });
});

it("submits provider-backed game presentation fields when editing", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn().mockResolvedValue(undefined);
  render(
    <CollectionEditDialog
      open
      mode={{
        kind: "edit",
        collection: {
          ...collectionFixture,
          type: "game",
          publisher: "Sega",
          platforms: "Dreamcast · Windows",
          releaseDate: "2000-05-25",
        },
      }}
      onClose={vi.fn()}
      onSubmit={onSubmit}
    />,
  );

  await user.click(screen.getByRole("button", { name: "저장" }));

  expect(onSubmit).toHaveBeenCalledWith(expect.objectContaining({
    publisher: "Sega",
    platforms: "Dreamcast · Windows",
    releaseDate: "2000-05-25",
  }));
});

it("submits a half-star personal rating for manga", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn().mockResolvedValue(undefined);
  render(<CollectionEditDialog open mode={{ kind: "edit", collection: collectionFixture }} onClose={vi.fn()} onSubmit={onSubmit} />);

  await user.selectOptions(screen.getByLabelText("내 별점"), "4.5");
  await user.click(screen.getByRole("button", { name: "저장" }));

  expect(onSubmit).toHaveBeenCalledWith(expect.objectContaining({ myScore: 4.5 }));
});

it("creates a series using the video collection type and TV search intent", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn().mockResolvedValue(undefined);
  render(<CollectionEditDialog open mode={{ kind: "create", type: "game" }} onClose={vi.fn()} onSubmit={onSubmit} />);
  await user.click(screen.getByRole("button", { name: "시리즈" }));
  expect(screen.getByRole("button", { name: "시리즈" })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("button", { name: "게임" })).toHaveAttribute("aria-pressed", "false");
  await user.type(screen.getByRole("textbox", { name: "이름" }), "  시리즈 제목  ");
  await user.click(screen.getByRole("button", { name: "저장" }));
  expect(onSubmit).toHaveBeenCalledWith({ name: "시리즈 제목", description: null, type: "movie" }, "tv");
});

const collectionFixture: CollectionSummary = {
  id: "work-1",
  name: "Provider title",
  description: "description",
  type: "manga",
  coverAssetId: null,
  selectedWorkArtworkId: null,
  selectedHeroArtworkId: null,
  selectedBackdropArtworkId: null,
  assetCount: 0,
  unreadReleaseCount: 0,
  year: 2024,
  originalTitle: null,
  runtimeMinutes: null,
  author: "Imported Author",
  developer: null,
  publisher: null,
  platforms: null,
  productionCompany: null,
  releaseDate: null,
  director: null,
  externalScore: 91,
  myScore: null,
  genres: "Fantasy",
  overview: "Imported overview",
  showcase: false,
  showcaseOrder: null,
  createdAt: "2026-08-20T00:00:00Z",
  updatedAt: "2026-08-20T00:00:00Z",
};

it("sends the loaded rating and memo as the personal base so unchanged fields are not overwritten", async () => {
  const user = userEvent.setup();
  const onSubmit = vi.fn().mockResolvedValue(undefined);
  render(<CollectionEditDialog open mode={{ kind: "edit", collection: { ...collectionFixture, type: "game", myScore: 3.5, description: "PC memo" } }} onClose={vi.fn()} onSubmit={onSubmit} />);

  await user.selectOptions(screen.getByLabelText("내 별점"), "5");
  await user.click(screen.getByRole("button", { name: "저장" }));

  expect(onSubmit).toHaveBeenCalledWith(expect.objectContaining({ myScore: 5, description: "PC memo", personalBase: { myScore: 3.5, description: "PC memo" } }));
});
