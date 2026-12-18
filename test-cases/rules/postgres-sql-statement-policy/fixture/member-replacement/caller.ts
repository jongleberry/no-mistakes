import type { Pool } from 'pg'

const fakePool = { query(_text: string) {} } as unknown as Pool

export function run(c: { db: Pool; other: Pool }) {
  c.db.query('TRUNCATE before_write')
  c.db = fakePool
  c.db.query('TRUNCATE after_write')
  c.other.query('TRUNCATE unchanged')
}

export function nested(c: { context: { db: Pool }; other: Pool }) {
  c.context.db.query('TRUNCATE before_context')
  c.context = { db: fakePool }
  c.context.db.query('TRUNCATE after_context')
  c.other.query('TRUNCATE outside_context')
}

export function computed(c: { db: Pool; db2: Pool }) {
  c['db'] = fakePool
  c.db.query('TRUNCATE after_computed')
  c.db2.query('TRUNCATE similar_name')
}
