import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { AssetSummary, LibraryGateway } from "../library/types";
import type { ArtistGateway } from "../artists/types";
import { AssetInspector } from "./AssetInspector";

const openUrl = vi.fn().mockResolvedValue(undefined);
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: (url: string) => openUrl(url) }));
afterEach(() => { cleanup(); openUrl.mockClear(); vi.unstubAllGlobals(); });

it("shows one-asset metadata and opens its source URL", async () => {
  const user = userEvent.setup();
  render(
    <LibraryProvider gateway={createGateway()}>
      <AssetInspector assets={[asset("a")]} open onOpenChange={vi.fn()} />
    </LibraryProvider>,
  );

  expect(screen.getByText("example.com/source/a")).toBeVisible();
  expect(screen.getByText("200×100")).toBeVisible();
  expect(screen.queryByText("a.png")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "출처 열기" }));
  expect(openUrl).toHaveBeenCalledWith("https://example.com/source/a");
});

it("edits source metadata, normalizes blank values, and returns the updated asset", async () => {
  const user = userEvent.setup();
  const updated = { ...completeAsset(), creatorName: "Updated Artist", creatorHandle: null };
  const updateAssetMetadata = vi.fn().mockResolvedValue(updated);
  const onAssetUpdated = vi.fn();
  render(
    <LibraryProvider gateway={createGateway(updateAssetMetadata)}>
      <AssetInspector assets={[completeAsset()]} open onOpenChange={vi.fn()} onAssetUpdated={onAssetUpdated} />
    </LibraryProvider>,
  );

  await user.click(screen.getByRole("button", { name: "출처 정보 편집" }));
  await user.clear(screen.getByLabelText("제작자 이름"));
  await user.type(screen.getByLabelText("제작자 이름"), "  Updated Artist  ");
  await user.clear(screen.getByLabelText("계정명"));
  await user.click(screen.getByRole("button", { name: "저장" }));

  expect(updateAssetMetadata).toHaveBeenCalledWith({
    assetId: "complete",
    sourcePublishedAt: "2026-08-01T10:20:30Z",
    creatorName: "Updated Artist",
    creatorHandle: null,
    creatorUrl: "https://x.com/example",
  });
  expect(onAssetUpdated).toHaveBeenCalledWith(updated);
});

it("keeps the draft open when saving fails", async () => {
  const user = userEvent.setup();
  const updateAssetMetadata = vi.fn().mockRejectedValue(new Error("저장 실패"));
  render(
    <LibraryProvider gateway={createGateway(updateAssetMetadata)}>
      <AssetInspector assets={[completeAsset()]} open onOpenChange={vi.fn()} />
    </LibraryProvider>,
  );

  await user.click(screen.getByRole("button", { name: "출처 정보 편집" }));
  await user.clear(screen.getByLabelText("제작자 이름"));
  await user.type(screen.getByLabelText("제작자 이름"), "Draft Artist");
  await user.click(screen.getByRole("button", { name: "저장" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("저장 실패");
  expect(screen.getByLabelText("제작자 이름")).toHaveValue("Draft Artist");
});

function createGateway(
  updateAssetMetadata = vi.fn(),
  listSourceGroupAssets = vi.fn().mockResolvedValue([]),
  artists?: ArtistGateway,
): LibraryGateway {
  return {
    updateAssetMetadata,
    listSourceGroupAssets,
    artists,
  } as unknown as LibraryGateway;
}

function completeAsset(): AssetSummary {
  return {
    ...asset("complete"),
    sourcePublishedAt: "2026-08-01T10:20:30Z",
    creatorName: "Example Artist",
    creatorHandle: "example",
    creatorUrl: "https://x.com/example",
    importSource: "browser_extension",
    importBatchId: "31d1f90c-214b-41e2-9d84-f9d964bb5bc3",
    originalModifiedAt: "2026-08-01T09:00:00Z",
  };
}

function asset(id: string): AssetSummary {
  return { id, title: null, originalName: `${id}.png`, byteSize: 1024, width: 200, height: 100, collectedAt: "2026-08-09T00:00:00Z", favorite: false, sourceUrl: `https://example.com/source/${id}`, sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null, importBatchId: null, originalModifiedAt: null, media: { kind: "image" } };
}
