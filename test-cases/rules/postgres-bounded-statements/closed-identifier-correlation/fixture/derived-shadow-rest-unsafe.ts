import { query } from "@example/db";

const tables = ["users"] as const;
function take(...tables: string[]) { consume(tables); }
consume(tables);
for (const table of tables) query(`DELETE FROM ${table}`);
