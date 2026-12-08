import { query } from "@example/db";

export function run(secondSql: string, thirdSql: string) {
  void query("SELECT 1");
  void query(secondSql);
  return query(thirdSql);
}
