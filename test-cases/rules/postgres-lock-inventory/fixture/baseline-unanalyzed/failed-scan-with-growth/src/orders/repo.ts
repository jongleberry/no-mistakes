import { query } from "@example/db";

export function reserveOrder(dynamicSql: string, secondSql: string) {
  void query(dynamicSql);
  // no-mistakes-disable-next-line postgres-lock-inventory: Legacy SQL dialect.
  void query("SELECT FROM ???;");
  return query(secondSql);
}
