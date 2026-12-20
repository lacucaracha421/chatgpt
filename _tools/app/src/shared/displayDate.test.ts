import { describe, expect, it } from "vitest";
import { daysUntil, ddayLabel, displayDate, displayDateTime, displayDDay } from "./displayDate";

const now = new Date(2026, 8, 23, 10, 30);
describe("displayDate", () => {
  it("uses the injected viewer year and local timestamp date", () => {
    const local = new Date(2027, 0, 1, 0, 15);
    expect(displayDate(local.toISOString(), local)).toBe("1.1");
    expect(displayDate(local.getTime(), now)).toBe("2027.1.1");
    expect(displayDate("2027-01-02", local)).toBe("1.2");
    expect(displayDate("2026-12-31", local)).toBe("2026.12.31");
  });
});

describe("displayDateTime", () => {
  it("uses time for today, 어제 for yesterday, and dates otherwise", () => {
    expect(displayDateTime(new Date(2026, 8, 23, 21, 45), now)).toBe("21:45");
    expect(displayDateTime(new Date(2026, 8, 22, 21, 45), now)).toBe("어제 21:45");
    expect(displayDateTime(new Date(2025, 8, 28, 21, 45), now)).toBe("2025.9.28");
    expect(displayDateTime(new Date(2025, 8, 28, 21, 45), now, { withTime: true })).toBe("2025.9.28 21:45");
    expect(displayDateTime("2026-09-23", now)).toBe("9.23");
    expect(displayDateTime(new Date(2026, 8, 23, 4, 20), now, { withDate: true })).toBe("9.23 04:20");
  });
});

describe("displayDDay", () => {
  it("uses local calendar days and leaves past dates to the date label", () => {
    expect(displayDDay("2026-09-29", now)).toBe("D-6");
    expect(displayDDay("2026-09-23T23:59", now)).toBe("오늘");
    expect(displayDDay("2026-09-22", now)).toBeNull();
  });
});

describe("daysUntil and ddayLabel", () => {
  it("counts local calendar days across month and year ends", () => {
    const eve = new Date(2026, 11, 31, 23, 59);
    expect(daysUntil("2027-01-01", eve)).toBe(1);
    expect(displayDDay("2027-01-01", eve)).toBe("D-1");
    expect(daysUntil("2026-12-31", eve)).toBe(0);
    expect(daysUntil("2026-12-30", eve)).toBe(-1);
    expect(daysUntil("2026-03-01", new Date(2026, 1, 28, 12))).toBe(1);
    expect(daysUntil("2028-02-29", new Date(2028, 1, 28))).toBe(1);
  });
  it("is null for unreadable values", () => {
    expect(daysUntil("2026-02-30", now)).toBeNull();
    expect(daysUntil("", now)).toBeNull();
    expect(daysUntil(null, now)).toBeNull();
  });
  it("reads 오늘, D-n, and nothing for the past or non-numbers", () => {
    expect(ddayLabel(0)).toBe("오늘");
    expect(ddayLabel(1)).toBe("D-1");
    expect(ddayLabel(365)).toBe("D-365");
    for (const value of [-1, null, undefined, Number.NaN, Number.POSITIVE_INFINITY]) expect(ddayLabel(value)).toBeNull();
  });
});
