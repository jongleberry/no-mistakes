import { query } from "@example/db";

declare function relay(strings: TemplateStringsArray, value: unknown): void;

const LOOP_ROWS = [
  { a_votes: "a_id", "😀": "tag_a", table: "users" },
  { a_votes: "b_id", "😀": "tag_b", table: "posts" },
] as const;

for (const { "\u{61}_votes": col, "\u{d83d}\u{de00}": tag, table } of LOOP_ROWS) {
  relay`${col}`;
  relay`${tag}`;
  query(`SELECT ${col} FROM ${table}`);
}

const FIND_ROWS = [
  { a_votes: "a_id", "😀": "tag_a", table: "users" },
  { a_votes: "b_id", "😀": "tag_b", table: "posts" },
] as const;

export function foundTagged(name: string) {
  const hit = FIND_ROWS.find((row) => row.table === name);
  if (!hit) return;
  const { "\u{61}_votes": col, "\u{d83d}\u{de00}": tag, table } = hit;
  relay`${col}`;
  relay`${tag}`;
  query(`SELECT ${col} FROM ${table}`);
}

const LOOP_OBJ_ROOT = [{ a_votes: { table: "users" } }] as const;
for (const { "\u{61}_votes": cfg } of LOOP_OBJ_ROOT) relay`${cfg}`;
const LOOP_OBJ_COPY = [...LOOP_OBJ_ROOT.map((r) => r.a_votes.table)];
for (const table of LOOP_OBJ_COPY) query(`SELECT 1 FROM ${table}`);

const FIND_OBJ_ROOT = [{ key: "x", a_votes: { table: "users" } }] as const;
export function findObjTagged() {
  const hit = FIND_OBJ_ROOT.find((r) => r.key === "x");
  if (!hit) return;
  const { "\u{61}_votes": cfg } = hit;
  relay`${cfg}`;
}
const FIND_OBJ_COPY = [...FIND_OBJ_ROOT.map((r) => r.a_votes.table)];
for (const table of FIND_OBJ_COPY) query(`SELECT 1 FROM ${table}`);
