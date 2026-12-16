import sql from "sql-template-strings";
import { query } from "@example/db";

export function repeat(both: boolean) {
  const request = sql`SELECT id FROM orders`;
  const fragment = sql`; SELECT DISTINCT id FROM orders`;
  request.append(fragment);
  if (both) request.append(fragment);
  query(request);
}
