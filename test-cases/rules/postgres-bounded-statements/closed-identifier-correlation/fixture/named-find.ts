import { query } from "@example/db";

const TABLES = [
  { table: "a_votes", column: "a_id" },
  { table: "b_votes", column: "b_id" },
] as const;
const selected = "a_votes";
const config = TABLES.find(row => row.table === selected);
if (!config) throw new Error("missing");
const { table, column } = config;
query(`SELECT ${column} FROM ${table} FOR UPDATE`);
