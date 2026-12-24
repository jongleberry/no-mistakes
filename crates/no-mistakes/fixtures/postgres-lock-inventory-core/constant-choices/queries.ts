import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";

interface Options {
  includeAwaitingApproval?: boolean;
}

function approvalClause(alias: string, options?: Options): string {
  return options?.includeAwaitingApproval === true
    ? `${alias}.rejected_at IS NULL`
    : `${alias}.approved_at IS NOT NULL`;
}

function accessClause(
  alias: string,
  approval: SQLStatement = sql`review.approved_at IS NOT NULL`,
): SQLStatement {
  return sql``.append(approval).append(sql` AND ${alias}.entered_at IS NOT NULL`);
}

function eligibilityFilter(alias: string, options?: Options): SQLStatement {
  return sql`(`
    .append(approvalClause(alias, options))
    .append(sql` AND `)
    .append(
      accessClause(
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
  await query(statement);
}

export async function lockPostOpaque(id: string, options?: Options) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilter("p", options))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

export async function lockPostConstant(id: string) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilter("p", {}))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

function eligibilityFilterBothSql(alias: string, options?: Options): SQLStatement {
  return sql`(`
    .append(approvalClause(alias, options))
    .append(sql` AND `)
    .append(
      accessClause(
        alias,
        options?.includeAwaitingApproval === true
          ? sql`TRUE`
          : sql`review.approved_at IS NOT NULL`,
      ),
    )
    .append(sql`)`);
}

export async function lockPostBothSqlOpaque(id: string, options?: Options) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilterBothSql("p", options))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

export async function lockPostBothSqlAbsent(id: string) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilterBothSql("p"))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

interface Wide {
  a?: boolean;
  b?: boolean;
  c?: boolean;
  d?: boolean;
  e?: boolean;
}

function wideFilter(alias: string, options?: Wide): SQLStatement {
  return sql`(`
    .append(options?.a === true ? sql`TRUE` : sql`FALSE`)
    .append(options?.b === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.c === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.d === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.e === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(sql`)`);
}

export async function lockPostWide(id: string, options?: Wide) {
  const statement = sql`SELECT `;
  statement
    .append(wideFilter("p", options))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

function lockingTail(id: string, options?: Options): SQLStatement {
  return sql`SELECT id FROM posts p WHERE p.id = ${id}`.append(
    options?.includeAwaitingApproval === true ? sql`` : sql` FOR SHARE`,
  );
}

export async function lockInOneForm(id: string, options?: Options) {
  await query(lockingTail(id, options));
}

export async function lockPostDoubleOpaque(id: string, options?: Options) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilter("p", options))
    .append(sql` AS a, `);
  statement
    .append(eligibilityFilter("p", options))
    .append(sql` AS b FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

function narrowFilter(alias: string, options?: Wide): SQLStatement {
  return sql`(`
    .append(options?.a === true ? sql`TRUE` : sql`FALSE`)
    .append(options?.b === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.c === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(options?.d === true ? sql` AND TRUE` : sql` AND FALSE`)
    .append(sql`)`);
}

export async function lockPostNarrow(id: string, options?: Wide) {
  const statement = sql`SELECT `;
  statement
    .append(narrowFilter("p", options))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

export async function constFiveVariable(o: Wide) {
  const text = `SELECT id FROM posts WHERE ${o.a ? "a" : "b"} AND ${o.b ? "c" : "d"} AND ${o.c ? "e" : "f"} AND ${o.d ? "g" : "h"} AND ${o.e ? "i" : "j"} FOR UPDATE`;
  await query(text);
}

export async function constFourVariable(o: Wide) {
  const text = `SELECT id FROM posts WHERE ${o.a ? "a" : "b"} AND ${o.b ? "c" : "d"} AND ${o.c ? "e" : "f"} AND ${o.d ? "g" : "h"} FOR UPDATE`;
  await query(text);
}

export async function runAnything(text: string) {
  await query(text);
}
