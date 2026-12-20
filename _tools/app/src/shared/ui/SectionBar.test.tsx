import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { SectionBar } from "./SectionBar";

afterEach(cleanup);

const options = [{ value: "game", label: "게임" }, { value: "av", label: "AV", count: 3, ariaLabel: "AV, 받은 품번 3개" }] as const;

it("names a counted section by its own label and changes the section", async () => {
  const onChange = vi.fn();
  render(<SectionBar label="유형" options={options} value="game" onChange={onChange} />);
  const av = screen.getByRole("radio", { name: "AV, 받은 품번 3개" });
  expect(av.querySelector(".ui-segmented__label .ui-segmented__count")).toHaveTextContent("3");
  await userEvent.click(av);
  expect(onChange).toHaveBeenCalledWith("av");
});
