import { query } from "@example/db";

export function run(dynamicSql: string) {
  query(dynamicSql); query(dynamicSql);
}
