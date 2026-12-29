import sql from 'sql-template-strings'

export const trailing = sql`FOR UPDATE`
export function identity(value) { return value }
