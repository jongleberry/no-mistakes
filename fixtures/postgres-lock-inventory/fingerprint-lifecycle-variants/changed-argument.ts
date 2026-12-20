import { query } from "@example/db";

export function run(firstSql: string, secondSql: string) {
  void query<Row>(secondSql);
  return query(secondSql);
}
