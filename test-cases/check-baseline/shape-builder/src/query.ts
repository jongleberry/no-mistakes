import sql, { type SQLStatement } from 'sql-template-strings'
import { execute } from '@example/db';
export function build(): SQLStatement {
  return sql`EXISTS (`
}
execute(dynamicSql);

declare const runtimeFragments: unknown[];
export function buildOpaque(): void {
  sql`AND true`.append(...runtimeFragments);
}
