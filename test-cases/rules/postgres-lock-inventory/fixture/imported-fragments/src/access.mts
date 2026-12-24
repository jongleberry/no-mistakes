import sql, { type SQLStatement } from "sql-template-strings";

/** One shared condition, used by every query that needs it. */
export function grantedSql({ ownerId, subjectId }: { ownerId: string; subjectId: SQLStatement }) {
  return sql`
    SELECT member.id FROM members member
    WHERE member.owner_id = ${ownerId} AND member.subject_id = `.append(subjectId);
}
