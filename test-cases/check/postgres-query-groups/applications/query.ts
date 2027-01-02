import { query, audit } from "@example/db";

export function check(text: string) {
  query(text); audit(text);
  query("EXPLAIN ANALYZE SELECT FROM");
}
