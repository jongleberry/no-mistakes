import { writeRow } from './sink.mjs';

export function forEachWithDefault(rows, cb = writeRow) {
  return rows.map((row) => cb(row));
}

export function exemptedForwarder(rows, cb) {
  return rows.map((row) => cb(row));
}

export function forwardToExempted(rows, cb) {
  return exemptedForwarder(rows, cb);
}
