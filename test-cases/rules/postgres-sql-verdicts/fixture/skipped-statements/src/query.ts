import { query } from "@example/db";

export function inspect(sql: string) {
  query("SELECT * FROM missing_relation");
  query(sql);
}
