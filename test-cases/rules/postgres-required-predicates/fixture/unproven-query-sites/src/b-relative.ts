import type { QueryExecutor } from "./executor";

export function relative(client: QueryExecutor) {
  client.query("SELECT id FROM users");
}
