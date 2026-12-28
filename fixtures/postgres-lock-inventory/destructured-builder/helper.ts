import sql from 'sql-template-strings'
export function imported(n) {
  const query = sql`/* imported */ SELECT id FROM items`
  query.append(sql` LIMIT ${n}`)
  return { query }
}
