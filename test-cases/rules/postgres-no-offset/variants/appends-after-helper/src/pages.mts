import sql from "sql-template-strings";
import { query } from "@example/db";
import { addActive, addWhere } from "./filters.mts";

export async function owned(owner: string, paged: boolean) {
  const statement = sql`SELECT id FROM users`;
  addWhere(statement, sql`owner = ${owner}`);
  if (paged) statement.append(sql` ORDER BY id OFFSET 5`); // findings: offset
  await query(statement); // findings: unanalyzable
}
export async function ownedInRole(owner: string, paged: boolean) {
  const statement = sql`SELECT id FROM users WHERE role = 'admin'`;
  addWhere(statement, sql`owner = ${owner}`);
  if (paged) statement.append(sql` ORDER BY id OFFSET 5`); // findings: offset
  await query(statement); // findings: unanalyzable
}
export async function active(paged: boolean) {
  const statement = sql`SELECT id FROM users`;
  addActive(statement);
  if (paged) statement.append(sql` ORDER BY id OFFSET 5`); // findings: offset
  await query(statement); // findings: unanalyzable
}
export async function repeated(owner: string, pages: number[]) {
  const statement = sql`SELECT id FROM users`;
  addWhere(statement, sql`owner = ${owner}`);
  for (const _ of pages) statement.append(sql` OFFSET 5`); // findings: offset
  await query(statement); // findings: unanalyzable
}
export async function always(owner: string) {
  const statement = sql`SELECT id FROM users`;
  addWhere(statement, sql`owner = ${owner}`);
  statement.append(sql` ORDER BY id OFFSET 5`); // findings: offset
  await query(statement);
}
export async function limited(owner: string, paged: boolean) {
  const statement = sql`SELECT id FROM users`;
  addWhere(statement, sql`owner = ${owner}`);
  if (paged) statement.append(sql` ORDER BY id LIMIT 5`);
  await query(statement); // findings: unanalyzable
}
export async function limitedAlways(owner: string) {
  const statement = sql`SELECT id FROM users`;
  addWhere(statement, sql`owner = ${owner}`);
  statement.append(sql` ORDER BY id LIMIT 5`);
  await query(statement);
}
