import { query } from "@example/db";

const tables = ["users"] as const;
for (const tables in groups) consume(tables);
for (const table of tables) query(`DELETE FROM ${table}`);
