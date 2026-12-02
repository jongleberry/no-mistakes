import { query } from "@example/db";

query("SELECT * FROM pg_catalog.pg_class");
query("SELECT * FROM pg_catalog.pg_inherits");

export function scan(tail: string) {
  query(`SELECT * FROM pg_catalog.pg_class ${tail}`);
  query(`SELECT * FROM pg_catalog.pg_inherits ${tail}`);
}
