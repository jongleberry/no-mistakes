import sql, { type SQLStatement } from "sql-template-strings";

export function titles(seed: SQLStatement, detail?: { fields: SQLStatement; link: SQLStatement }) {
  const draft = seed.append(sql`b.id`);
  if (detail) draft.append(detail.fields);
  draft.append(sql` FROM books b`);
  if (detail) draft.append(detail.link);
  return draft;
}
