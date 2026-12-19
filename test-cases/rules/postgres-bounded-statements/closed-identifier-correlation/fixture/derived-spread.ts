import { query } from "@example/db";

const SOURCES: readonly ["user", "post"] = ["user", "post"];
export const TABLES = SOURCES.map(name => ({ table: `${name}s` }));
const ROWS = [...TABLES];
const config = ROWS.find(row => row.table === "users");
if (!config) throw new Error("missing");
query(`SELECT 1 FROM ${config.table} FOR UPDATE`);
