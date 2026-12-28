import { sql } from "@example/db";

export const ACTIVE_LOCKED = sql`a = 1 FOR UPDATE`;
export default ACTIVE_LOCKED;

export function localWrap(x) {
  return sql`active ${x}`;
}
