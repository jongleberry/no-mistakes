import { query } from "db";
import { items } from "./items.mts";

export function run(key: string) {
  const item = items.find(row => row.kind === key);
  if (!item) throw new Error();
  query(`SELECT * FROM ${item.relation}`);
  query(`TRUNCATE ${item.relation}`);
  query(statement);
}
