import { query } from "@example/db";
import { table } from "@example/runtime-sql";

export function withImportedTable() {
  query(`SELECT id FROM ${table};
    SELECT FROM;
    SELECT id FROM accounts`);
  query(`SELECT (._);
    SELECT id FROM ${table};
    SELECT FROM;
    SELECT id FROM accounts`);
}

export function withMutatedTable(tail: string) {
  const tables = { current: "accounts" };
  query(`SELECT id FROM ${tables.current};
    SELECT FROM;
    SELECT id FROM accounts`);
  tables.current = tail;
}
