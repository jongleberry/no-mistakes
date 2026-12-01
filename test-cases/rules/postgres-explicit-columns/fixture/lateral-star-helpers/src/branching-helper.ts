import sql, { SQLStatement } from "sql-template-strings";

export function startWidgetCandidates(
  listed: boolean,
  withCounts: boolean,
  search?: string,
): SQLStatement {
  const query = sql`WITH candidates AS MATERIALIZED (SELECT c.id, c.name`;
  query.append(sql`, counts.item_count`);
  appendCandidateFrom(query, { listed, withCounts, search });
  query.append(sql` WHERE c.deleted_at IS NULL)`);
  return query;
}

function appendCandidateFrom(
  query: SQLStatement,
  options: { listed: boolean; withCounts: boolean; search?: string },
): void {
  const { listed, withCounts, search } = options;
  if (listed && !search) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets c WHERE c.id = counts.widget_id) c ON TRUE`);
    return;
  }
  if (withCounts) {
    query.append(sql` FROM widget_counts counts
      JOIN widgets c ON c.id = counts.widget_id`);
  } else {
    query.append(sql` FROM widgets c`);
  }
  if (search) appendTextProbe(query, search);
}

function appendTextProbe(query: SQLStatement, search: string): void {
  query.append(sql` AND c.name ILIKE ${search}`);
}
