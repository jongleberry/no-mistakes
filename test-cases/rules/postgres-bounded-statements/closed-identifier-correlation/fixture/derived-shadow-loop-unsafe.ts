import { query } from "@example/db";

const tables = ["users"] as const;
for (const tables of groups) consume(tables);
consume(tables);
for (const table of tables) query(`DELETE FROM ${table}`);
