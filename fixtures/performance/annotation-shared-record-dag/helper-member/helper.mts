import sql from 'sql-template-strings'
export function build(h: any) { const y = h.x; return sql`SELECT 1 FROM t WHERE id = ${y}` }
