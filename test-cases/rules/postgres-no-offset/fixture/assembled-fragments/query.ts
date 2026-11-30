import { query } from "@example/db";
import sql from "sql-template-strings";

export function load(filter: string) {
  const q = sql`SELECT id FROM entries WHERE active`;
  q.append(filter);
  q.append(sql` AND id NOT IN (SELECT id FROM retired_entries)`);
  q.append(sql` AND (SELECT count(*) FROM entries) > 0`);
  q.append(sql` AND updated_at < now()`);
  q.append(sql` ORDER BY id OFFSET 0`);
  return query(q);
}

export function clean(filter: string) {
  const q = sql`SELECT id FROM entries`;
  q.append(filter);
  q.append(" ORDER BY id LIMIT 10 /* OFFSET 2 */");
  return query(q);
}

export function inline(filter: string) {
  return query(
    "SELECT id FROM entries WHERE active " +
      filter +
      ` AND id NOT IN (SELECT id FROM archived_entries)
        AND (SELECT count(*) FROM archived_entries) > 0
        AND updated_at < now()`
  );
}
