import sql, { type SQLStatement } from "sql-template-strings";

export type LookupOptions = { staff?: boolean; userId: string | null };

function buildNodeValid(alias: string, options: LookupOptions): SQLStatement {
  if (options.staff) return sql`(`.append(`${alias}.removed_at IS NULL`).append(")");
  return sql`COALESCE(`
    .append(`${alias}.removed_at IS NULL OR ${alias}.owner_id = `)
    .append(sql`${options.userId})`);
}

export function buildLookupLateral(
  parentSql: string,
  rootId: string | SQLStatement,
  options: LookupOptions,
  guard: SQLStatement = sql`true`,
): SQLStatement {
  return sql`LEFT JOIN LATERAL (SELECT k.id, `
    .append(buildNodeValid("k", options))
    .append(sql` AS is_valid FROM nodes k WHERE k.parent_id = `)
    .append(parentSql)
    .append(sql` AND k.root_id = `)
    .append(typeof rootId === "string" ? sql`${rootId}` : rootId)
    .append(sql` AND `)
    .append(guard)
    .append(sql` LIMIT 1) lookup ON true`);
}
