import { sql } from "@example/db";

const ACTIVE_LOCKED = sql`a = 1 FOR UPDATE`;

export function pick() {
  const chosen = ACTIVE_LOCKED;
  return chosen;
}
