import { query } from "@example/db";

const SOURCES = [{ table: "users", active: true }] as const;
const ROWS = SOURCES.filter(r => r.active);
for (const row of ROWS) query(`DELETE FROM ${row.table}`);
