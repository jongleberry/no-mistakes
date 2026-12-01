import sql, { SQLStatement } from "sql-template-strings";

export function appendRawTextTail(query: SQLStatement, listed: boolean, filter: string): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets h WHERE h.id = counts.widget_id) h ON TRUE`);
    query.append(` WHERE ${filter}`);
    return;
  }
  query.append(sql` FROM widgets h`);
}

export function appendOpaqueTail(query: SQLStatement, listed: boolean, filter: SQLStatement): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets k WHERE k.id = counts.widget_id) k ON TRUE WHERE`);
    query.append(filter);
    return;
  }
  query.append(sql` FROM widgets k`);
}
