import { query } from "@example/db";

export function run(firstSql: string, secondSql: string) {
  void query<Row>(firstSql);
  void query<Row>(firstSql);
  return query(secondSql);
}
