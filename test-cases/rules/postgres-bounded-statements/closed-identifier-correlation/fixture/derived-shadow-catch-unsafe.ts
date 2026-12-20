import { query } from "@example/db";

const tables = ["users"] as const;
try { run(); } catch (tables) { consume(tables); }
consume(tables);
for (const table of tables) query(`DELETE FROM ${table}`);
