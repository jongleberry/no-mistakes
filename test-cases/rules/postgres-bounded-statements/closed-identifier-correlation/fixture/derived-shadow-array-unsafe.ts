import { query } from "@example/db";

const tables = ["users"] as const;
{ const [tables] = groups; consume(tables); }
consume(tables);
for (const table of tables) query(`DELETE FROM ${table}`);
