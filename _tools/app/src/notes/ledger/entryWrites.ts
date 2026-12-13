/**
 * Shared write helpers for subscription ledger notes.
 */
import type { Note } from "../store";
import { keyBetween } from "../model";
import { ledgerLimitProblem, ledgerSizeProblem, sortRecurring, type Planned, type Recurring } from "./model";

/** The order key that puts a new recurring/planned item after the existing ones. */
export function orderAfter<T extends Recurring | Planned>(list: T[]): string {
  const sorted = sortRecurring(list);
  return keyBetween(sorted.length ? sorted[sorted.length - 1]!.order : null, null);
}

export const ledgerSaveProblem = (note: Note) => ledgerLimitProblem(note) ?? ledgerSizeProblem(note);
