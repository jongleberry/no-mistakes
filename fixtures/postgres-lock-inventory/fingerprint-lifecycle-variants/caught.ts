import { query } from "@example/db";

export function run(firstSql: string, secondSql: string) {
  try {
    void query<Row>(firstSql);
    return query(secondSql);
  } catch (error) {
    throw error;
  }
}
