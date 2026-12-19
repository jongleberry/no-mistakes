import { query } from "@example/db";

const rows = [
  { table: "a_votes", column: "a_id" },
  { table: "b_votes", column: "b_id" },
  { table: "c_votes", column: "c_id" },
] as const;

export function afterFind(key: "a_votes" | "b_votes" | "c_votes") {
  const found = rows.find(row => row.table === key);
  if (!found) return;
  if (key !== "a_votes" && key !== "c_votes") return;
  query(`SELECT ${found.column} FROM ${key} FOR UPDATE`);
}

export function betweenFinds(key: string) {
  const first = rows.find(row => row.table === key);
  if (!first) return;
  if (key !== "a_votes" && key !== "c_votes") return;
  const second = rows.find(row => row.table === key);
  if (!second) return;
  query(`SELECT ${second.column} FROM ${second.table} FOR UPDATE`);
}
