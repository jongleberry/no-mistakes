import { sql } from "@example/db";
import type { TransactionQuery } from "@example/db/types";
import { unavailable } from "./missing";

function visible() {
  return sql`EXISTS (
    SELECT 1 FROM books x WHERE l.book = x.id
      AND x.withdrawn IS NULL AND x.replaced_by IS NULL
  ) OR l.kind = 'map' OR l.kind = 'game'`;
}

export function list(query: TransactionQuery, bypass: boolean) {
  query(sql`SELECT b.id FROM loans l LEFT JOIN books b ON l.book = b.id WHERE `.append(visible()));
  const stmt = sql`SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book WHERE `;
  let guard = visible();
  if (bypass) guard = sql`TRUE`;
  query(stmt.append(guard));
  query(sql`SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book WHERE `.append(unavailable()));
}
