import { describe, expect, it } from "vitest";
import { fitSpineAuthor, verticalSpineRuns, verticalSpineText } from "./verticalText";

describe("vertical spine text", () => {
  it("maps punctuation and brackets to vertical presentation forms", () => {
    expect(verticalSpineText("가, 나、다. 라。 마: 바; 사! 아? 자… 차...")).toBe("가︐ 나︑다︒ 라︒ 마︓ 바︔ 사︕ 아︖ 자︙ 차︙");
    expect(verticalSpineText("(가)[나]「다」『라』《마》〈바〉【사】")).toBe("︵가︶﹇나﹈﹁다﹂﹃라﹄︽마︾︿바﹀︻사︼");
    expect(verticalSpineText("가 - 나 ~ 다〜라 마ー")).toBe("가 ︱ 나 〜 다〜라 마︱");
    expect(verticalSpineText("정말!? 진짜!!")).toBe("정말⁉ 진짜‼");
  });
  it("combines short digit runs and makes longer runs upright, including Latin-attached digits", () => {
    expect(verticalSpineRuns("제12권 3부 2024년 WATCH2")).toEqual([
      { text: "제", orientation: "mixed" }, { text: "12", orientation: "combined" }, { text: "권 ", orientation: "mixed" }, { text: "3", orientation: "combined" },
      { text: "부 ", orientation: "mixed" }, { text: "2024", orientation: "upright" }, { text: "년 WATCH", orientation: "mixed" }, { text: "2", orientation: "combined" },
    ]);
  });
  it("fits authors without dropping letters or going below 7px", () => {
    const fit = (author: string, available: number, base = 10) => fitSpineAuthor(author, { available, base, length: text => text.length * base });
    expect(fit("Kenta", 100)).toMatchObject({ fontSize: 10, inlineScale: 1 });
    expect(fit("Shinohara Kenta", 72)).toMatchObject({ fontSize: 8, inlineScale: 1 });
    const long = fit("First VeryLongAuthorName", 20);
    expect(long.columns).toEqual(["First", "VeryLongAuthorName"]);
    expect(long.fontSize).toBe(7);
    expect(18 * long.fontSize * long.inlineScale).toBeCloseTo(20);
    expect(fit("작가", 100, 4).fontSize).toBe(7);
    expect(fit("", 0)).toMatchObject({ columns: [], inlineScale: 1 });
  });
});
