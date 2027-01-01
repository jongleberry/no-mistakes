import sql, { type SQLStatement } from "sql-template-strings";
import { read } from "@example/db";

function appendVisibility(statement: SQLStatement, alias: string, userId: string | null): void {
  if (!userId) {
    statement.append(sql`false`);
    return;
  }
  statement.append(sql`EXISTS (SELECT 1 FROM hidden_nodes WHERE hidden_nodes.node_id = `);
  statement.append(alias);
  statement.append(sql`.id)`);
}

function buildWalk(source: "walk" | "walk_rows"): SQLStatement {
  return sql`SELECT id FROM `.append(source).append(sql` w`);
}

export async function mutationOnly(rootId: string, userId: string | null) {
  const statement = sql`SELECT n.id, `;
  appendVisibility(statement, "n", userId);
  statement.append(sql` AS is_hidden FROM nodes n WHERE n.id = ${rootId}`);
  return read(statement);
}

export async function returnedOnly(rootId: string) {
  const statement = sql`SELECT w.id FROM (`;
  statement.append(buildWalk("walk"));
  statement.append(sql`) w WHERE w.id = ${rootId}`);
  return read(statement);
}

export async function combined(rootId: string, userId: string | null) {
  const statement = sql`
    WITH RECURSIVE heads AS MATERIALIZED (SELECT id FROM nodes WHERE id = ${rootId})
    SELECT h.id, `;
  appendVisibility(statement, "h", userId);
  statement.append(sql` AS is_hidden FROM (`);
  statement.append(buildWalk("walk"));
  statement.append(sql`) w CROSS JOIN LATERAL (SELECT p.id FROM nodes p WHERE p.parent_node_id = w.id) c`);
  return read(statement);
}

function buildRankedWalk(source: "walk" | "walk_rows", byDepth: boolean, limit: number): SQLStatement {
  const grouping = byDepth ? "w.id, w.depth" : "w.id";
  const ordering = byDepth
    ? "w.depth, w.id"
    : "w.id";
  return sql`SELECT w.id, (${limit}::integer - w.used) AS avail FROM `
    .append(source)
    .append(sql` w WHERE w.used < ${limit} GROUP BY `)
    .append(grouping)
    .append(sql` ORDER BY `)
    .append(ordering);
}

export async function ternaryHelperOnly(rootId: string) {
  const statement = sql`SELECT w.id FROM (`;
  statement.append(buildRankedWalk("walk", false, 10));
  statement.append(sql`) w WHERE w.id = ${rootId}`);
  return read(statement);
}

export async function repeatedMutation(rootId: string, userId: string | null, afterId?: string) {
  const statement = sql`SELECT n.id, `;
  if (afterId) statement.append(sql` n.id > ${afterId} AND `);
  appendVisibility(statement, "n", userId);
  statement.append(sql` AS first_hidden, `);
  appendVisibility(statement, "p", userId);
  statement.append(sql` AS parent_hidden FROM nodes n JOIN nodes p ON p.id = n.parent_id WHERE n.id = ${rootId}`);
  return read(statement);
}

function buildValidNode(alias: string, options: { staff?: boolean; userId: string | null }): SQLStatement {
  if (options.staff) return sql`(`.append(`${alias}.removed_at IS NULL`).append(")");
  return sql`COALESCE(`
    .append(`${alias}.removed_at IS NULL AND (${alias}.approved_at IS NOT NULL OR ${alias}.owner_id = `)
    .append(sql`${options.userId}), false)`);
}

function wrapNodeAccess(options: { staff?: boolean; userId: string | null; active?: boolean }): SQLStatement {
  return buildAccessFilter({ ...options, active: false });
}

function buildAccessFilter(options: { staff?: boolean; userId: string | null; active?: boolean }): SQLStatement {
  const statement = sql`(`;
  statement.append(buildValidNode("n", options));
  if (!options.staff) {
    statement.append(sql` AND n.owner_id = ${options.userId}`);
  }
  return statement.append(sql`)`);
}

export async function objectSpreadComposition(rootId: string, userId: string | null) {
  const statement = sql`SELECT n.id FROM nodes n WHERE n.id = ${rootId} AND `;
  statement.append(wrapNodeAccess({ userId, staff: false }));
  return read(statement);
}

function buildTypeofGuard(rootId: string | SQLStatement): SQLStatement {
  return sql`SELECT id FROM nodes WHERE id = `
    .append(typeof rootId === "string" ? sql`${rootId}` : rootId);
}

export async function typeofGuard(rootId: string) {
  const statement = sql`SELECT n.id FROM nodes n WHERE EXISTS (`;
  statement.append(buildTypeofGuard(rootId));
  statement.append(sql`)`);
  return read(statement);
}
