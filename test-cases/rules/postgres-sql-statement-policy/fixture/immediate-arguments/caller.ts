import type { Pool } from 'pg'

const fakePool = { query(_text: string) {} } as unknown as Pool

export function arrow(c: { db: Pool }) {
  ((u: Pool) => c.db.query('TRUNCATE fake_arrow'))(c.db = fakePool)
}

export function expression(c: { db: Pool }) {
  (function (u: Pool) { c.db.query('TRUNCATE fake_function') })(c.db = fakePool)
}

export function nested(c: { db: Pool }) {
  ((u: Pool) => c.db.query('TRUNCATE fake_nested'))((() => c.db = fakePool)())
}

export function before(c: { db: Pool }) {
  ((u: unknown) => { c.db = fakePool })(c.db.query('TRUNCATE real_argument'))
}
