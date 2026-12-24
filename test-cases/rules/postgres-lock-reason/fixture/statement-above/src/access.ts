import sql, { type SQLStatement } from 'sql-template-strings'

export function memberSql({ owner, subject }: { owner: SQLStatement; subject: SQLStatement }): SQLStatement {
  return sql`
    SELECT m.id FROM members m WHERE m.owner_id = `
    .append(owner)
    .append(sql`
      AND m.subject_id = `)
    .append(subject)
}
