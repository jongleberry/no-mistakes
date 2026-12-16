import sql from "sql-template-strings";
import { query } from "@example/db";

export function optional(both: boolean) {
  const request = sql`SELECT id FROM orders`;
  const prefix = sql`; SELECT`;
  if (both) {
    request.append(prefix);
    request.append(sql` id FROM orders UNION SELECT id FROM archived_orders`);
  }
  request.append(prefix);
  request.append(sql` DISTINCT id FROM orders`);
  query(request);
}

export function fluent() {
  const fragment = sql`; SELECT DISTINCT id FROM orders`;
  query(sql`SELECT id FROM orders`.append(fragment).append(fragment));
}
