import sql, { SQLStatement } from "sql-template-strings";

export function appendCandidateFrom(query: SQLStatement, listed: boolean): void {
  query.append(sql`, counts.widget_id`);
  if (listed) {
    query.append(sql`, c.id FROM widget_counts counts`);
    query.append(sql` JOIN LATERAL (
      SELECT * FROM widgets WHERE id = counts.widget_id
    ) c ON TRUE`);
  } else {
    query.append(sql`, fallback.id FROM widget_counts counts`);
    query.append(sql` LEFT JOIN LATERAL (
      SELECT * FROM widgets WHERE id = counts.widget_id
    ) fallback ON TRUE`);
  }
}

export function appendCandidateJoin(query: SQLStatement): void {
  query.append(sql` /* Continue the caller's FROM */ CROSS JOIN LATERAL (
    SELECT * FROM widgets
  ) c`);
}

export function appendSharedStar(query: SQLStatement, whole: boolean): void {
  if (whole) {
    query.append(sql`, c.*`);
  } else {
    query.append(sql`, c.id`);
  }
  query.append(sql` FROM widget_counts counts JOIN LATERAL (
    SELECT * FROM widgets WHERE id = counts.widget_id
  ) c ON TRUE`);
}

export function appendOneOpaqueArm(query: SQLStatement, listed: boolean, tail: string): void {
  if (listed) {
    query.append(sql` FROM widget_counts counts JOIN LATERAL (
      SELECT * FROM widgets WHERE id = counts.widget_id
    ) c ON TRUE`);
    query.append(tail);
  } else {
    query.append(sql` FROM widget_counts counts JOIN LATERAL (
      SELECT * FROM widgets WHERE id = counts.widget_id
    ) c ON TRUE`);
  }
}

export function appendJoinAndWholeRow(query: SQLStatement): void {
  query.append(sql` JOIN LATERAL (
    SELECT * FROM widgets
  ) c ON TRUE`);
  query.append(sql` WHERE c IS NOT NULL`);
}

export function appendNestedArms(query: SQLStatement, listed: boolean, named: boolean): void {
  if (listed) {
    if (named) {
      query.append(sql`, c.name`);
    } else {
      query.append(sql`, c.id`);
    }
    query.append(sql` FROM widget_counts counts JOIN LATERAL (
      SELECT * FROM widgets WHERE id = counts.widget_id
    ) c ON TRUE`);
  } else {
    query.append(sql` FROM widgets c WHERE c IS NOT NULL`);
  }
}

export function appendManyProjectionAlternatives(query: SQLStatement, flags: boolean[]): void {
  if (flags[0]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[1]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[2]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[3]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[4]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  query.append(sql` FROM widget_counts counts JOIN LATERAL (
    SELECT * FROM widgets WHERE id = counts.widget_id
  ) c ON TRUE`);
  if (flags[5]) {
    query.append(sql` CROSS JOIN LATERAL (SELECT * FROM items) picked`);
  } else {
    query.append(sql` CROSS JOIN items picked WHERE to_jsonb(picked) IS NOT NULL`);
  }
}

export function appendManyWholeRowAlternatives(query: SQLStatement, flags: boolean[]): void {
  if (flags[0]) query.append(sql`, c.*`);
  else query.append(sql`, c.id`);
  if (flags[1]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[2]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[3]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[4]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  query.append(sql` FROM widget_counts counts JOIN LATERAL (
    SELECT * FROM widgets WHERE id = counts.widget_id
  ) c ON TRUE`);
}

export function appendManyAlternativesWithOpaqueArm(
  query: SQLStatement,
  flags: boolean[],
  tail: string,
): void {
  if (flags[0]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[1]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[2]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[3]) query.append(sql`, 1`);
  else query.append(sql`, 0`);
  if (flags[4]) {
    query.append(sql` CROSS JOIN LATERAL (SELECT * FROM widgets) known_arm`);
  } else {
    query.append(sql` CROSS JOIN LATERAL (SELECT * FROM items) opaque_arm`);
    query.append(tail);
  }
}
