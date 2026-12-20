import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { CaseInside, CaseScore, type CasePerson } from "./CaseInside";
afterEach(cleanup);
const cast = (count: number): CasePerson[] => Array.from({ length: count }, (_, index) => ({ id: String(index), name: `Performer ${index + 1}`, role: "performer", order: index }));

describe("CaseInside booklet", () => {
  it.each(["game", "movie", "av"])("masks the entire %s inside before rendering artwork or cast", type => {
    const { container } = render(<CaseInside title="Secret" type={type} privacy hero="/secret-hero" front="/secret-front" record={[["내 별점", <CaseScore score={5} />]]} facts={[["품번", "SECRET-123"]]} people={[{ ...cast(1)[0]!, portrait: <img src="/secret-person" alt="Secret person" /> }]} />);
    expect(screen.getByLabelText("비공개 모드")).toBeInTheDocument();
    expect(container.querySelector("img, .case-manual, .case-av-book, .case-cast")).toBeNull();
    expect(container.textContent).toBe("");
  });
});
