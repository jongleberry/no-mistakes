import { query } from "@example/db";

const SOURCES = [{ name: "user", election: true }, { name: "post", election: false }] as const;
const ROWS = [...SOURCES.flatMap(r => r.election ? [{ table: `${r.name}s` }] : [])];
for (const row of ROWS) query(`DELETE FROM ${row.table}`);
