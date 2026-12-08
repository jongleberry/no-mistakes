import { writeRow } from "./sink.mjs";

type Handler = (row: unknown) => unknown;

function batchAssertedArrow(rows: unknown[], cb: Handler) {
  return rows.map(((row: unknown) => cb(row)) as Handler);
}

function batchAssertedNamed(rows: unknown[], cb: Handler) {
  const step = (row: unknown) => cb(row);
  return rows.map(step as Handler);
}

export function runAssertedArrow(rows: unknown[]) {
  return batchAssertedArrow(rows, writeRow);
}

export function runAssertedNamed(rows: unknown[]) {
  return batchAssertedNamed(rows, writeRow);
}
