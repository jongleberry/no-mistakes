import { write } from "@example/db";
import sql from "sql-template-strings";
import type { SQLStatement } from "sql-template-strings";

interface Options {
  includeAwaitingApproval?: boolean;
}

function reviewClause(alias: string, options?: Options): string {
  return options?.includeAwaitingApproval === true
    ? `${alias}.rejected_at IS NULL`
    : `${alias}.approved_at IS NOT NULL`;
}

function entryClause(
  alias: string,
  review: SQLStatement = sql`entry.approved_at IS NOT NULL`,
): SQLStatement {
  return sql``.append(review).append(sql` AND ${alias}.entered_at IS NOT NULL`);
}

function eligibilityFilter(alias: string, options?: Options): SQLStatement {
  return sql`(`
    .append(reviewClause(alias, options))
    .append(sql` AND `)
    .append(
      entryClause(
        alias,
        options?.includeAwaitingApproval === true ? sql`TRUE` : undefined,
      ),
    )
    .append(sql`)`);
}

export async function lockPost(id: string) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilter("p", { includeAwaitingApproval: true }))
    .append(sql` AS a, `);
  statement
    .append(eligibilityFilter("p"))
    .append(sql` AS b FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await write(statement);
}

interface Wide {
  pinned?: boolean;
  reviewed?: boolean;
  entered?: boolean;
  approved?: boolean;
  current?: boolean;
}

function wideFilter(alias: string, options?: Wide): SQLStatement {
  return sql`(`
    .append(options?.pinned === true ? sql`TRUE` : sql`FALSE`)
    .append(options?.reviewed === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.entered === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.approved === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.current === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(sql`)`);
}

export async function lockWide(id: string, options?: Wide) {
  const statement = sql`SELECT `;
  statement
    .append(wideFilter("p", options))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await write(statement);
}

export async function lockFiveVariable(o: Wide) {
  const text = `SELECT id FROM posts WHERE ${o.pinned ? "a" : "b"} AND ${o.reviewed ? "c" : "d"} AND ${o.entered ? "e" : "f"} AND ${o.approved ? "g" : "h"} AND ${o.current ? "i" : "j"} FOR UPDATE`;
  await write(text);
}

export async function lockFourVariable(o: Wide) {
  const text = `SELECT id FROM posts WHERE ${o.pinned ? "a" : "b"} AND ${o.reviewed ? "c" : "d"} AND ${o.entered ? "e" : "f"} AND ${o.approved ? "g" : "h"} FOR UPDATE`;
  await write(text);
}

export async function runAnything(text: string) {
  await write(text);
}
