import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";
import * as fragments from "./spread-fragments.mts";
import { ACTIVE_LOCKED } from "./spread-fragments.mts";

function page({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export function activeSpread(options: { filter?: SQLStatement }) {
  return page({ filter: fragments.ACTIVE_LOCKED, ...options });
}

export function namedSpread(options: { filter?: SQLStatement }) {
  return page({ filter: ACTIVE_LOCKED, ...options });
}

export function calledSpread(options: { filter?: SQLStatement }) {
  return page({ filter: fragments.CALLED, ...options });
}

export function packagedSpread(options: { filter?: SQLStatement }) {
  return page({ filter: fragments.PACKAGED, ...options });
}

export function plainMember() {
  return page({ filter: fragments.PLAIN_LIMIT });
}
