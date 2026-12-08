import { writeRow } from "./sink.mjs";

export function readFixedPair(cb: (n: number) => unknown) {
  const keys = [1, 2] as const;
  return keys.map((k) => cb(k));
}

export function runFixedPair() {
  return readFixedPair(writeRow);
}
