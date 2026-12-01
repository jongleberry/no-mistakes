import sql, { SQLStatement } from "sql-template-strings";

export function appendNullTest(query: SQLStatement): void {
  query.append(sql` FROM widget_counts counts
    JOIN LATERAL (SELECT * FROM widgets c WHERE c.id = counts.widget_id) c ON TRUE`);
  query.append(sql` WHERE c IS NOT NULL`);
}

export function appendOrderByRow(query: SQLStatement): void {
  query.append(sql` FROM widget_counts counts
    JOIN LATERAL (SELECT * FROM widgets d WHERE d.id = counts.widget_id) d ON TRUE`);
  query.append(sql` ORDER BY d`);
}

export function appendRowJson(query: SQLStatement): void {
  query.append(sql`, to_jsonb(e)`);
  query.append(sql` FROM widget_counts counts
    JOIN LATERAL (SELECT * FROM widgets e WHERE e.id = counts.widget_id) e ON TRUE`);
}

export function appendBranchedNullTest(query: SQLStatement, listed: boolean): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets f WHERE f.id = counts.widget_id) f ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets f WHERE f IS NOT NULL`);
}

export function appendOpeningStar(query: SQLStatement, listed: boolean): void {
  query.append(sql`SELECT *`);
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets g WHERE g.id = counts.widget_id) g ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets g`);
}

export function appendDistinctFromRow(query: SQLStatement, listed: boolean): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets m WHERE m.id = counts.widget_id) m ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets m WHERE ROW(m.id) IS DISTINCT FROM m`);
}
