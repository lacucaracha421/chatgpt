import { describe, expect, it } from "vitest";
import { calendarPayments, releaseCalendarModel } from "./homeCalendarModel";
import type { Note } from "../notes/store";
import type { Recurring } from "../notes/ledger/model";

const entry = (name: string, date: string | null, fresh = false) => ({ name, date, fresh });

describe("release calendar model", () => {
  it("puts each release in its day, NEW first, and keeps the source order otherwise", () => {
    const rows = [entry("a", "2026-09-26"), entry("b", "2026-09-26", true), entry("c", "2026-09-26"), entry("d", "2026-09-22", true)];
    const { days } = releaseCalendarModel(rows, "2026-09-26");
    expect(days[5]!.entries.map(row => row.name)).toEqual(["b", "a", "c"]);
    expect(days[1]!.entries.map(row => row.name)).toEqual(["d"]);
  });

});

const recurring = (extra: Partial<Recurring> = {}): Recurring => ({ id: "netflix", name: "넷플릭스", amount: 13500, every: 1, unit: "month", start: "2026-01-26", until: null, trial: false, order: "a", memo: "", ...extra });
const ledger = (extra: Partial<Note> = {}): Note => ({ id: "ledger", title: "가계부", body: "", type: "ledger", deleted: false, pinned: true, pending: false, conflict: false, localRevision: 1, createdAt: "", updatedAt: "", recurring: [recurring()], ...extra });

describe("calendar activity", () => {
  it("places monthly charges and trial ends on their exact dates, once per trial", () => {
    const payments = calendarPayments([ledger({ recurring: [recurring(), recurring({ id: "trial", name: "체험", start: "2026-09-28", trial: true })] })], "2026-09-26");
    expect(payments).toEqual([
      { key: "ledger:netflix:2026-09-26", date: "2026-09-26", noteId: "ledger", label: "넷플릭스 13,500원" },
      { key: "ledger:trial:2026-09-28", date: "2026-09-28", noteId: "ledger", label: "체험 무료 끝남" },
    ]);
    const model = releaseCalendarModel([], "2026-09-26", 2, { payments });
    expect(model.days[5]!.payments).toEqual([payments[0]]);
    expect(model.days[7]!.payments).toEqual([payments[1]]);
  });

  it("hides locked, concealed, archived and deleted ledgers even if their bodies remain present", () => {
    const hidden = [ledger({ redacted: true }), ledger({ concealed: true }), ledger({ archived: true }), ledger({ deleted: true }), ledger({ type: "secret" })];
    expect(calendarPayments(hidden, "2026-09-26")).toEqual([]);
  });

  it("keeps all payments reachable and counts only the lines after the first two as overflow", () => {
    const payments = calendarPayments([ledger({ recurring: Array.from({ length: 5 }, (_, index) => recurring({ id: String(index) })) })], "2026-09-26");
    const model = releaseCalendarModel([], "2026-09-26", 2, { payments });
    expect(model.days[5]!.payments).toHaveLength(5);
    expect(model.days[5]!.paymentOverflow).toBe(3);
    expect(model.days[4]!.paymentOverflow).toBe(0);
  });

});
