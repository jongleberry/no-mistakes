import { query } from "@example/db";

const base = [
  { tag: "😀", table: "first_table" },
] as const;
const rows = [
  ...base,
  { tag: "\u{d83d}\u{de00}", table: "second_table" },
  { tag: "other", table: "third_table" },
] as const;

for (const row of rows) {
  if (row.tag === "😀") query(`SELECT id FROM ${row.table}`);
  if (row.tag === "\u{d83d}\u{de00}") query(`SELECT id FROM ${row.table}`);
}

export function locals() {
  const cooked: string = "first_table";
  const unsupported: string = "\ud800";
  query(`SELECT id FROM ${cooked}`);
  query(`SELECT id FROM ${unsupported}`);
}
