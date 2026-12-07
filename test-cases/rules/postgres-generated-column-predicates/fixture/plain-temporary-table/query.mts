import { query } from "@example/db";

export const run = (sql: string) => query(sql);
