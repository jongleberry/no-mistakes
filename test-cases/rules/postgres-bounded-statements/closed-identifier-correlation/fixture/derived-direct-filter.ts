import { query } from "@example/db";

const SOURCES = [{ table: "users" }] as const;
const ROWS = SOURCES.filter(r => enabled(r));
for (const row of ROWS) query(`DELETE FROM ${row.table}`);
