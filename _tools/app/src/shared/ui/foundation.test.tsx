import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Field, TextInput } from "./TextInput";
import { SegmentedControl } from "./SegmentedControl";
import { Tabs } from "./Tabs";

afterEach(cleanup);

describe("shared foundation controls", () => {
  it("wires Field errors to its TextInput", () => {
    render(
      <Field label="Title" error="Title is required">
        <TextInput />
      </Field>,
    );

    const input = screen.getByRole("textbox");
    const error = screen.getByRole("alert");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveAttribute("aria-describedby", error.id);
    expect(error).toHaveTextContent("Title is required");
  });

  it("uses radio semantics and arrow navigation for SegmentedControl", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(
      <SegmentedControl
        label="View"
        options={[{ value: "list", label: "List" }, { value: "grid", label: "Grid" }]}
        value="list"
        onChange={onChange}
      />,
    );

    const list = screen.getByRole("radio", { name: "List" });
    expect(screen.getByRole("radiogroup", { name: "View" })).toBeInTheDocument();
    expect(list).toHaveAttribute("aria-checked", "true");
    list.focus();
    await user.keyboard("{ArrowRight}");

    expect(onChange).toHaveBeenCalledWith("grid");
    expect(screen.getByRole("radio", { name: "Grid" })).toHaveFocus();
  });

  it("uses tab semantics, counts, and arrow navigation for Tabs", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(
      <Tabs
        label="Library sections"
        tabs={[{ value: "all", label: "All", count: 4 }, { value: "saved", label: "Saved" }]}
        value="all"
        onChange={onChange}
      />,
    );

    const all = screen.getByRole("tab", { name: "All 4" });
    expect(screen.getByRole("tablist", { name: "Library sections" })).toBeInTheDocument();
    expect(all).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("4")).toHaveClass("ui-tabs__count");
    all.focus();
    await user.keyboard("{ArrowRight}");

    expect(onChange).toHaveBeenCalledWith("saved");
    expect(screen.getByRole("tab", { name: "Saved" })).toHaveFocus();
  });
});
