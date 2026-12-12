import { equal } from "node:assert/strict";

function verify() { equal(1, 1); }
function invoke(callback: () => void) { callback(); }

export function shadow(safe: unknown, items: unknown) { return [safe, items]; }
export function expose() { return [unsafe, leaked]; }

const items = [verify] as const;
const leaked = [verify] as const;
const safe = { group: items } as const;
const unsafe = { group: [verify] } as const;
const indirect = { group: leaked } as const;

export function eligible() {
  for (const run of safe["group"]) invoke(run);
}
export function escapedTable() {
  for (const run of unsafe["group"]) invoke(run);
}
export function escapedArray() {
  for (const run of indirect["group"]) invoke(run);
}
