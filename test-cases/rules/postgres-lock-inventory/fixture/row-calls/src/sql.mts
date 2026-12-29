import sql from 'sql-template-strings'
export const lock = sql`FOR UPDATE`
export function selectRow() { return sql`SELECT ids FROM groups` }
export function findMembers(ids) { return sql`SELECT id FROM members WHERE id = ANY(${ids})` }
