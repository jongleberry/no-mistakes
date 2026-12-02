import { execute } from "@example/first-db";

export function first(sql: string, client: {query(statement: string): void}) {
  execute(sql);
  client.query("SELECT id FROM first_table");
}
