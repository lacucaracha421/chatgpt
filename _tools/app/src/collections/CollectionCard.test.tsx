vi.mock("../library/LibraryContext", () => ({ useLibrary: () => ({ gateway: {}, library: null }) }));

// Raster lifecycle is covered separately; jsdom has no canvas/WebGL implementation.
vi.mock("./physical/collectibleRuntime", async (importOriginal) => ({
  ...await importOriginal<typeof import("./physical/collectibleRuntime")>(),
  acquireCover: (_request: unknown, listener: (value: null) => void) => { listener(null); return () => undefined; },
  attachLiveBook: (_host: unknown, _request: unknown, onReady: (value: boolean) => void) => { onReady(false); return { tilt: () => undefined, refresh: () => undefined, dispose: () => undefined }; },
}));

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CollectionSummary } from "../library/types";
import { CollectionCard } from "./CollectionCard";

beforeEach(() => { vi.useFakeTimers({ toFake: ["Date"] }); vi.setSystemTime(new Date(2026, 8, 23)); });
afterEach(() => { cleanup(); vi.useRealTimers(); });

const sample: CollectionSummary = {
  id: "c1",
  name: "Sample",
  description: null,
  type: "game",
  coverAssetId: null,
  selectedWorkArtworkId: null,
  selectedHeroArtworkId: null,
  selectedBackdropArtworkId: null,
  assetCount: 3,
  unreadReleaseCount: 0,
  year: 2019,
  originalTitle: null,
  runtimeMinutes: null,
  author: "Wrong",
  developer: "Developer",
  publisher: null,
  platforms: null,
  productionCompany: "Wrong",
  releaseDate: null,
  director: null,
  externalScore: 87,
  myScore: 5,
  genres: null,
  overview: null,
  showcase: false,
  showcaseOrder: null,
  createdAt: "t",
  updatedAt: "t",
};

describe("CollectionCard", () => {
  it("keeps click and cover alt behavior", () => {
    const onClick = vi.fn();
    render(<CollectionCard collection={sample} coverUrl="cover.jpg" selected={true} onClick={onClick} />);
    expect(screen.getByRole("img", { name: "Sample" })).toHaveAttribute("src", "cover.jpg");
    expect(screen.getByRole("img", { name: "Sample" })).toHaveAttribute("decoding", "async");
    expect(screen.getByRole("button")).toHaveAttribute("aria-selected", "true");
    screen.getByRole("button").click();
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("replaces a failed cover with the placeholder and retries a changed URL", () => {
    const view = render(
      <CollectionCard collection={sample} coverUrl="broken.jpg" selected={false} onClick={vi.fn()} />,
    );

    fireEvent.error(screen.getByRole("img", { name: "Sample" }));
    expect(screen.queryByRole("img", { name: "Sample" })).not.toBeInTheDocument();
    expect(document.querySelector(".collection-card__placeholder")).toBeInTheDocument();

    view.rerender(
      <CollectionCard collection={sample} coverUrl="working.jpg" selected={false} onClick={vi.fn()} />,
    );
    expect(screen.getByRole("img", { name: "Sample" })).toHaveAttribute("src", "working.jpg");
    expect(screen.getByRole("img", { name: "Sample" })).toHaveAttribute("decoding", "async");
  });
});
