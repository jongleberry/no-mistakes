import { query } from "@example/db";

export function run(firstSql: string, secondSql: string) {

  void query(firstSql);
  return query(secondSql);
}
