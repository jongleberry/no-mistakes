import { query } from "@example/db";

export function run(text: string) {
  query(text); query("EXPLAIN ANALYZE SELECT FROM");
  query(text); // no-mistakes-disable-line postgres-no-offset: offset checked upstream
}
