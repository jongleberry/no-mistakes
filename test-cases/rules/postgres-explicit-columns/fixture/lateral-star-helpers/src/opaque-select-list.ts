import sql, { SQLStatement } from "sql-template-strings";

export function appendItemSelect(
  query: SQLStatement,
  extra: SQLStatement | null,
  semantic: boolean,
): void {
  query.append(sql`SELECT
      items.id,
      items.kind
  `);
  if (extra) appendSelectExpression(query, extra, "extra_score");
  query.append(sortSelectColumn(semantic));
  if (semantic) {
    query.append(sql`
      FROM item_candidates
      CROSS JOIN LATERAL (
        SELECT picked.* FROM items picked
        WHERE picked.id = item_candidates.id
        LIMIT 1
      ) items
    `);
  } else {
    query.append(sql`\n    FROM items\n`);
  }
}

function sortSelectColumn(semantic: boolean): SQLStatement {
  return semantic ? sql`,\n      items.title AS sort_title\n    ` : sql``;
}

function appendSelectExpression(
  query: SQLStatement,
  expression: SQLStatement,
  alias: string,
): void {
  query.append(sql`,\n      `);
  query.append(expression);
  query.append(` AS ${alias}\n    `);
}
