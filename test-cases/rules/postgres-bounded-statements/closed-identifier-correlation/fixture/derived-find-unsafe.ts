import { query } from "@example/db";

const TABLES = [{ table: "users" }, { table: "posts" }, { table: "other" }] as const;
function pick(kind: "post" | "user") {
  const c = TABLES.find(t => t.table === (read(kind) === "post" ? "posts" : "users"));
  if (!c) throw new Error("unknown");
  return query(`SELECT 1 FROM ${c.table} FOR UPDATE`);
}
