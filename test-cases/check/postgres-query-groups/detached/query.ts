import { pool, query, audit } from "@example/db";

export function check(text: string) {
  Reflect.apply(pool.query, pool, [text]);
  query(text); audit(text);
}
