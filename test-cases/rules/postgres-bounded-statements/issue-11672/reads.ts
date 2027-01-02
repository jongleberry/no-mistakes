import type { Query } from '@example/db'
import sql from 'sql-template-strings'

export async function save(
  r: { query: Query } & ({ k: string } | { k?: never }),
  id: string,
) {
  const { k } = r
  await r.query(sql`INSERT INTO books (id, title) VALUES (${id}, ${k ? 'x' : null}) RETURNING id`)
}

export function list(r: { query: Query; k: string }) {
  const { k: title } = r
  return r.query(sql`SELECT id FROM books WHERE title = ${title}`)
}

export function direct(r: { query: Query; k: string }) {
  return r.query(sql`SELECT id FROM books WHERE title = ${r.k}`)
}
