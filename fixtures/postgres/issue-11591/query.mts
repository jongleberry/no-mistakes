export function build(opts: {id?: string, other?: string}) {
  const values: unknown[] = [1]
  const filters: string[] = []
  if (opts.id !== undefined) {
    values.push(opts.id)
    filters.push(`AND id = $${values.length}::uuid`)
  }
  if (opts.other !== undefined) {
    values.push(opts.other)
    filters.push(`AND other = $${values.length}::uuid`)
  }
  const text = `SELECT id FROM foo WHERE x = $1 ${filters.join(' ')}`
  return { text, values }
}
