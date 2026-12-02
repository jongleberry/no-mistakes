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

export function appendDistinctStar(query: SQLStatement, listed: boolean): void {
  query.append(sql`SELECT DISTINCT *`);
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets h WHERE h.id = counts.widget_id) h ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets h`);
}

export function appendAllStar(query: SQLStatement, listed: boolean): void {
  query.append(sql`SELECT ALL *`);
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets i WHERE i.id = counts.widget_id) i ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets i`);
}

export function appendDistinctOnStar(query: SQLStatement, listed: boolean): void {
  query.append(sql`SELECT DISTINCT ON (coalesce(j.id, counts.widget_id)) /* projection */ *`);
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets j WHERE j.id = counts.widget_id) j ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets j`);
}

export function appendQuotedRow(query: SQLStatement, listed: boolean): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets w WHERE w.id = counts.widget_id) "C" ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets "C" WHERE "C" IS NOT NULL`);
}

export function appendDifferentQuotedRow(query: SQLStatement, listed: boolean): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets w WHERE w.id = counts.widget_id) c ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets "C" WHERE "C" IS NOT NULL`);
}

export function appendNestedQuantifiedStar(query: SQLStatement, listed: boolean): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets w WHERE w.id = counts.widget_id) w ON TRUE`);
    return;
  }
  query.append(sql` FROM widgets w WHERE EXISTS (SELECT DISTINCT * FROM widget_counts)`);
}

export function appendOpenQuantifiedStar(query: SQLStatement, listed: boolean): void {
  query.append(sql`(SELECT DISTINCT *`);
  if (listed) {
    query.append(sql` FROM widget_counts counts
      JOIN LATERAL (SELECT * FROM widgets w WHERE w.id = counts.widget_id) w ON TRUE`);
    query.append(sql`)`);
    return;
  }
  query.append(sql` FROM widgets w)`);
}
