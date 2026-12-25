import sql, { type SQLStatement } from "sql-template-strings";

export interface Options {
  includeAwaitingApproval?: boolean;
}

export function approvalClause(alias: string, options?: Options): string {
  return options?.includeAwaitingApproval === true
    ? `${alias}.rejected_at IS NULL`
    : `${alias}.approved_at IS NOT NULL`;
}

export function accessClause(
  alias: string,
  approval: SQLStatement = sql`review.approved_at IS NOT NULL`,
): SQLStatement {
  return sql``.append(approval).append(sql` AND ${alias}.entered_at IS NOT NULL`);
}

export function eligibilityFilter(alias: string, options?: Options): SQLStatement {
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
