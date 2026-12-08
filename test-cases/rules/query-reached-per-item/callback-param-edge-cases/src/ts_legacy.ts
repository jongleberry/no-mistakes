import { writeRow } from "./sink.mjs";

type Handler = (row: unknown) => unknown;

function batchAngleAssertedNamed(rows: unknown[], cb: Handler) {
  const step = (row: unknown) => cb(row);
  return rows.map(<Handler>step);
}

export function runAngleAssertedNamed(rows: unknown[]) {
  return batchAngleAssertedNamed(rows, writeRow);
}
