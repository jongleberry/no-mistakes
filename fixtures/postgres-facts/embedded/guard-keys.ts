import { query } from "@example/db";

const rows = [
  { tag: "\u{d83d}\u{de00}", table: "users" },
  { tag: "other", table: "posts" },
] as const;

for (const row of rows) {
  query(`SELECT id FROM ${row.tag === "\u{d83d}\u{de00}" ? "users" : "posts"}`);
}

export function lookup() {
  const literal = rows.find((row) => row.tag === "\u{d83d}\u{de00}");
  if (!literal) return;
  query(`SELECT id FROM ${literal.table}`);
  const key = "\u{d83d}\u{de00}";
  const named = rows.find((row) => row.tag === key);
  if (!named) return;
  query(`SELECT id FROM ${named.table}`);
}

const base = [
  { tag: "\u{d83d}\u{de00}", table: "users" },
  { tag: "other", table: "posts" },
] as const;
const derived = [...base.map((r) => r)] as const;
for (const row of derived) {
  if (row.tag === "\u{d83d}\u{de00}") query(`SELECT id FROM ${row.table}`);
}

const tuple: readonly [{ tag: "\u{d83d}\u{de00}"; table: "users" }] = [
  { tag: "\u{d83d}\u{de00}", table: "users" },
] as const;
export function typed(table: (typeof tuple)[number]["table"]) {
  query(`SELECT id FROM ${table}`);
}

const tables = { "\u{d83d}\u{de00}": "users", other: "posts" } as const;
export function mapped(key: "\u{d83d}\u{de00}" | "other") {
  query(`SELECT id FROM ${tables[key]}`);
}

for (const row of rows) {
  query(`SELECT id FROM ${row.tag === "\ud800" ? "users" : "posts"}`);
  query(`SELECT id FROM ${row.tag === "other" ? "\ud800" : "posts"}`);
}
