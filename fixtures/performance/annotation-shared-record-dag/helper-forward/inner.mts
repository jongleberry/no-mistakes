import sql from 'sql-template-strings'
export function inner(h: any) { const y = h; return sql`SELECT 1 FROM t WHERE id = ${y}` }
