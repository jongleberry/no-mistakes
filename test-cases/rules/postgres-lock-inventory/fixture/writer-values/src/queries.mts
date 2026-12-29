import sql from 'sql-template-strings'

export function selectOwner(identity, ownerId) {
  return sql`SELECT user_id AS "userId" FROM members WHERE kind = ${identity.kind} AND id = ${ownerId}`
}

export function lockOwner(userId) {
  return sql`SELECT id FROM members WHERE user_id = ${userId} FOR UPDATE`
}

export const lock = sql`FOR UPDATE`
export async function getLock() { return sql`FOR UPDATE` }
