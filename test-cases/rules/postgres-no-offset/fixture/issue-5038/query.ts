import { query } from "@example/db";
import sql from "sql-template-strings";

export function unknownBoundary(filter: string) {
  const q = sql`SELECT id FROM entries WHERE active `;
  q.append(filter);
  q.append("OFFSET 10");
  return query(q);
}

export function whitespaceBoundary(filter: string) {
  const q = sql`SELECT id FROM entries WHERE active `;
  q.append(filter);
  q.append(" OFFSET 20");
  return query(q);
}

export function identifierPrefix(filter: string) {
  const q = sql`SELECT my_`;
  q.append("lower(note)");
  q.append(filter);
  return query(q);
}

export function punctuationBoundary(filter: string) {
  const q = sql`SELECT (`;
  q.append("lower(note)");
  q.append(filter);
  return query(q);
}

export function groupingTail(filter: string) {
  const q = sql`SELECT category FROM entries `;
  q.append(filter);
  q.append(" GROUP BY category OFFSET 30");
  return query(q);
}

export function multipleStatements(filter: string) {
  const q = sql`SELECT id FROM entries `;
  q.append(filter);
  q.append(` OFFSET 40;
    SELECT lower(note) FROM entries OFFSET 41`);
  return query(q);
}

export function havingTail(filter: string) {
  const q = sql`SELECT category FROM entries GROUP BY category `;
  q.append(filter);
  q.append(` HAVING
    (SELECT COUNT(*) FROM blocked) > 0
    OFFSET 50`);
  return query(q);
}

export function leadingPiece(filter: string, suffix: string) {
  const q = sql`SELECT id FROM entries `;
  q.append(filter);
  q.append(" " +
    "OFFSET 60 " + suffix + " ");
  return query(q);
}

export function unprovenLeadingPiece(filter: string, suffix: string) {
  const q = sql`SELECT id FROM entries `;
  q.append(filter);
  q.append("OFFSET 70 " + suffix + " ");
  return query(q);
}

export function unprovenNumberEnd(filter: string, suffix: string) {
  const q = sql`SELECT id FROM entries `;
  q.append(filter);
  q.append(" OFFSET 80" + suffix + " ");
  return query(q);
}

export function fluentBoundary(filter: string) {
  const q = sql`SELECT id FROM entries `;
  return query(q.append(filter).append("OFFSET 90").append(" OFFSET 91"));
}

export function concatenatedPunctuation(filter: string) {
  const q = sql`SELECT id FROM entries`;
  q.append(filter + " WHERE (" + "lower(note) = 'archived'" + ")");
  return query(q);
}
