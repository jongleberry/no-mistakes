import { execute } from "@example/second-db";

export function second(sql: string, client: {query(statement: string): void}) {
  execute(sql);
  client.query("SELECT id FROM second_table");
}
