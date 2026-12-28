import { sql } from "@example/db";

const ACTIVE_LOCKED = sql`a = 1 FOR UPDATE`;

function inner() {
  return ACTIVE_LOCKED;
}

export function pick() {
  return inner();
}
