import { query } from "@example/db";

export function reserveOrder(dynamicSql: string) {
  void query(dynamicSql);
  return query("SELECT FROM ???;");
}
