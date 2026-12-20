import { query } from "@example/db";

const TABLES = [{ table: "users" }, { table: "posts" }, { table: "other" }] as const;
function run(voteTable: "posts" | "users") {
  const config = voteTable === "users" ? TABLES[0] : TABLES[3];
  return query(`SELECT 1 FROM ${config.table} FOR UPDATE`);
}
