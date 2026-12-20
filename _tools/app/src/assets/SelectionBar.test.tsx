import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { AssetView } from "../library/types";
import { SelectionBar } from "./SelectionBar";

const baseProps = {
  view: { kind: "classification", classificationId: null } as AssetView,
  selectedCount: 3,
  batchPending: false,
  onTrash: vi.fn(),
  onClearSelection: vi.fn(),
};

afterEach(cleanup);

it("sets the selected asset as the collection cover when exactly one is selected", async () => {
  const user = userEvent.setup();
  const onSetCover = vi.fn();
  render(
    <SelectionBar
      {...baseProps}
      view={{ kind: "collection", collectionId: "collection-1" }}
      selectedCount={1}
      onSetCover={onSetCover}
    />,
  );

  await user.click(screen.getByRole("button", { name: "대표 이미지로 지정" }));
  expect(onSetCover).toHaveBeenCalledOnce();
});

it("disables batch actions while a batch operation is pending", () => {
  render(<SelectionBar {...baseProps} batchPending />);

  expect(screen.getByRole("button", { name: "휴지통으로" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "선택 해제" })).not.toBeDisabled();
});
