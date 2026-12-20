import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { CountBadge } from "./Badge";
import { DDay } from "./DDay";
import { Skeleton } from "./Skeleton";

afterEach(cleanup);

describe("Badge and CountBadge", () => {
  it("formats counts with separators, units and an optional cap", () => {
    const { rerender } = render(<CountBadge value={1284} />);
    expect(screen.getByText("1,284")).toBeInTheDocument();
    rerender(<CountBadge value={23} unit="장" variant="scrim" />);
    expect(screen.getByText("23장")).toBeInTheDocument();
    rerender(<CountBadge value={120} max={99} variant="corner" />);
    expect(screen.getByText("99+")).toBeInTheDocument();
    rerender(<CountBadge value={99} max={99} variant="corner" />);
    expect(screen.getByText("99")).toBeInTheDocument();
  });

});

describe("DDay", () => {
  it("shows 오늘 on the day and D-n before it", () => {
    const { rerender } = render(<DDay days={0} />);
    expect(screen.getByText("오늘")).toBeInTheDocument();
    rerender(<DDay days={3} />);
    expect(screen.getByText("D-3")).toBeInTheDocument();
  });

});

describe("Skeleton", () => {
  it("announces one placeholder and hides decorative siblings", () => {
    const { container } = render(<><Skeleton label="작가 목록" /><Skeleton label={null} /></>);
    expect(screen.getByRole("status", { name: "작가 목록" })).toHaveClass("ui-skeleton");
    expect(container.querySelectorAll(".ui-skeleton")[1]).toHaveAttribute("aria-hidden", "true");
    expect(screen.getAllByRole("status")).toHaveLength(1);
  });
});
