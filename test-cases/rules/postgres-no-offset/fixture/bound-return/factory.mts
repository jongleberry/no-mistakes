import tag from 'sql-template-strings'

export function page(date: Date) {
  return tag`SELECT id FROM books WHERE added > ${date}
    OFFSET 2`
}

export function filtered(input: { id: number }) {
  const { id } = input
  return tag`SELECT id FROM books WHERE id = ${id}`
}
