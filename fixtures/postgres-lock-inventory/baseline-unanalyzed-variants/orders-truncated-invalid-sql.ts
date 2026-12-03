import sql from "sql-template-strings";
import { query } from "@example/db";

export function reserveOrder(items: string[]) {
  let request = sql`SELECT FROM ???;`;
  for (const item of items) request.append(sql`SELECT ${item};`);
  return query(request);
}
