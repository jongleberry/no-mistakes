import { query } from "@example/db";

export function renamed(firstSql: string, secondSql: string) {
  void query<Row>(firstSql);
  return query(secondSql);
}
