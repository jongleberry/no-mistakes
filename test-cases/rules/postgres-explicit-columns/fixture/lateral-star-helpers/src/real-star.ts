import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

export function loadWholeItems(sort: string) {
  const q = sql`SELECT *`;
  q.append(sortColumn(sort));
  q.append(sql` FROM items`);
  return query(q);
}

function sortColumn(sort: string): SQLStatement {
  return sort === "title" ? sql`, items.title AS sort_title` : sql``;
}

export function startWholeWidgets(listed: boolean): SQLStatement {
  const q = sql`SELECT c.id`;
  appendWholeWidgetFrom(q, listed);
  return q;
}

function appendWholeWidgetFrom(q: SQLStatement, listed: boolean): void {
  if (listed) {
    q.append(sql`, c.* FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets c WHERE c.id = counts.widget_id) c ON TRUE`);
    return;
  }
  q.append(sql` FROM widgets c`);
}
