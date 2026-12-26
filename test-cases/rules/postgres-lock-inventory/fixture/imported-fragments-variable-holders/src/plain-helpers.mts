import twinSql from "sql-template-strings";
import { sql } from "@example/db";

export function byIds(ids: string[]) {
  return sql`SELECT id FROM members WHERE id = ANY(${ids})`;
}
export function countMembers(page: { limit: number }) {
  return sql`SELECT count(*) FROM members WHERE score > ${page.limit}`;
}
export function listMembers(page: { limit: number }) {
  return sql`SELECT id FROM members LIMIT ${page.limit}`;
}
export function rowsIn(rows: { id: number; name: string }[]) {
  return sql`SELECT id FROM members WHERE id = ANY(${rows})`;
}
export function twinByIds(ids: string[]) {
  return twinSql`SELECT id FROM members WHERE id = ANY(${ids})`;
}
export function twinListMembers(page: { limit: number }) {
  return twinSql`SELECT id FROM members LIMIT ${page.limit}`;
}
