import { query } from "@example/db";

export function reserveOrder(dynamicSql: string) {
  void query(dynamicSql);
  // no-mistakes-disable-next-line postgres-lock-inventory: Reviewed opening line.
  return query(`SELECT id
FROM ;`);
}
