import { query } from "@example/db";

export function scan(tail: string) {
  return query(`SELECT * FROM pg_catalog.pg_class ${tail}`);
}
