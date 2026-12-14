import sql from "sql-template-strings";
import { execute } from "@example/executor";

export function run() {
  return execute(sql`SELECT id FROM glazes`);
}
