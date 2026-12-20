import { query } from "@example/db";
import { configure } from "./mutate";

const PRIVATE = [{ table: "a_votes", column: "id" }];
export const PUBLIC_COPY = [...PRIVATE];
export const PUBLIC = [{ table: "a_votes", column: "id" }];
const PRIVATE_COPY = [...PUBLIC];
export const NAMES = ["id"];
const SAVED = [...NAMES];
configure();
export const LATER_COPY = [...PRIVATE];
const LEFT = [...PRIVATE.map((c) => ({ table: c.table, column: c.column }))];
const RIGHT = [...PRIVATE_COPY.map((c) => ({ table: c.table, column: c.column }))];
const STRINGS = [...SAVED.map((column) => ({ table: "a_votes", column: column }))];

export async function readLeft(table: string) {
  const found = LEFT.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readRight(table: string) {
  const found = RIGHT.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}

export async function readStrings(table: string) {
  const found = STRINGS.find((c) => c.table === table);
  if (!found) return;
  return query(`SELECT id FROM a_votes WHERE ${found.column} = $1`, [1]);
}
