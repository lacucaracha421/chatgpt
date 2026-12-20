import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { CollectionCase, type CaseData } from "./CollectionCase";
afterEach(cleanup);
const data: CaseData = { title: "Game", front: "/front", platform: "sw2", privacy: false };
const props = { open: false, onOpenChange: vi.fn() };

it("generates a back only without real back art and outside privacy mode", () => {
  const { container, rerender } = render(<CollectionCase {...props} data={data} backContent={{ overview: "Story" }} />);
  expect(screen.getByLabelText("생성 뒤표지")).toHaveTextContent("Story");
  rerender(<CollectionCase {...props} data={{ ...data, back: "/real-back" }} />);
  expect(screen.queryByLabelText("생성 뒤표지")).toBeNull();
  expect(screen.getByRole("img", { name: "Game 뒷면" })).toHaveAttribute("src", "/real-back");
  rerender(<CollectionCase {...props} data={{ ...data, privacy: true }} backContent={{ hero: "/secret", overview: "Secret" }} />);
  expect(screen.queryByLabelText("생성 뒤표지")).toBeNull();
  expect(container.querySelector(".k-back .case-mask")).toBeInTheDocument();
  expect(container).not.toHaveTextContent("Secret");
});
