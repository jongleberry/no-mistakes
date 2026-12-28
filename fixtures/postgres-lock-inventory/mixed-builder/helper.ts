import sql from 'sql-template-strings'

export function imported(id) {
  const text = sql`SELECT id FROM remote_items FOR SHARE`
  return { text, values: [id], metadata: makeMetadata(id) }
}
