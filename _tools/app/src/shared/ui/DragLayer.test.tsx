import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { DragLayer } from "./DragLayer";

describe("DragLayer", () => {
  it("shows the destination and move action during a series drop", () => {
    render(<DragLayer destination="‘게임’ 시리즈로 이동" state={{ phase: "dragging", payload: { kind: "assets", assetIds: ["asset-1"] }, x: 10, y: 20 }} />);

    expect(screen.getByText("1개 자산 · ‘게임’ 시리즈로 이동")).toBeInTheDocument();
  });
});
