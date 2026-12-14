import sql from "sql-template-strings";
import { execute } from "@example/executor";

export function load() {
  return execute(sql`SELECT id FROM glazes`);
}
