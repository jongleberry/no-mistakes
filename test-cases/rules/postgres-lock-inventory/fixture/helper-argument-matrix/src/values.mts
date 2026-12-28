import { sql } from "@example/db";

export const NIL = "none";
export const DEFAULT_ID = 42;
export const ACTIVE_LOCKED = sql`active FOR UPDATE`;
export const identity = (x) => x;
export function locking() {
  return sql`active FOR UPDATE`;
}
function makeLocking() {
  return locking;
}
export const factory = makeLocking();
export const named = function other(on) {
  return on ? sql`active FOR UPDATE` : sql`active`;
};
