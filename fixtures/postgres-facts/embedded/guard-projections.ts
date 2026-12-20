import { query } from "@example/db";

const rows = [
  { tag: "😀", table: "first_table" },
  { tag: "\u{d83d}\u{de00}", table: "second_table" },
  { tag: "other", table: "third_table" },
] as const;

for (const row of rows) {
  if (row.tag === "😀") query(`SELECT id FROM ${row.table}`);
  if (row.tag === "\u{d83d}\u{de00}") query(`SELECT id FROM ${row.table}`);
}

const choices = [
  { table: "first_table", sibling: "votes" },
  { table: "second_table", sibling: "posts" },
] as const;

export function checked(input: (typeof choices)[number]) {
  const row: (typeof choices)[number] = input;
  const { table, sibling } = row;
  if (table !== "first_table") throw new Error();
  query(`SELECT id FROM ${table}`);
  query(`SELECT id FROM ${sibling}`);
}
