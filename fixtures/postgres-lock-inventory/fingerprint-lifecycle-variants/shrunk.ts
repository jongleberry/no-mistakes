import { query } from "@example/db";

export function run(secondSql: string) {
  void query("SELECT 1");
  return query(secondSql);
}
