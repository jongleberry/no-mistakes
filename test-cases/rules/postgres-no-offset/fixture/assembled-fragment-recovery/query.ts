import { query } from "@example/db";
import sql from "sql-template-strings";

export function appendWithLeadingText(filter: string) {
  const q = sql`SELECT id FROM entries WHERE active`;
  q.append(" AND true " + filter + " OFFSET 1");
  return query(q);
}

export function appendWithSeparator(filter: string) {
  return query("SELECT id FROM entries WHERE active " + filter + " " + "OFFSET 10");
}

export function malformedFollowingStatement(filter: string) {
  return query("SELECT id FROM entries WHERE active " + filter + " ORDER BY id OFFSET 20 LIMIT 2; SELECT * FROM ");
}

export function quotedSuffix(filter: string) {
  const q = sql`SELECT id FROM entries`;
  q.append(filter + " WHERE note = '" + "value");
  q.append(" OFFSET 30");
  q.append("'");
  return query(q);
}

export function declarationTail(filter: string) {
  const tail = " OFFSET 40";
  return query("SELECT id FROM entries WHERE active " + filter + tail);
}

export function offsetInOneBranch(filter: string, quoted: boolean) {
  const prefix = quoted ? " AND label = '" : " AND active ";
  return query("SELECT id FROM entries WHERE active " + prefix + filter + " OFFSET 50");
}
