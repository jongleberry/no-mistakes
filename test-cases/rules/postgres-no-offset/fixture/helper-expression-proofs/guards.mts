import sql from 'sql-template-strings'

function checkName(value: string) {
  if (!/^[a-z]+$/.test(value)) throw new Error('Invalid name')
  return value
}

function clause(mode: string | Date, name = 'items') {
  const since = mode instanceof Date ? mode : null
  const filter = `WHERE
    active`
  const table = `${checkName(name)} ${filter}`
  return sql` FROM `.append(`${table}`).append(sql` AND created > ${since}`)
}

export function select({ page = false }: { page?: boolean } = {}) {
  return sql`SELECT code`.append(clause('all')).append(page ? ' OFFSET 2' : '')
}
