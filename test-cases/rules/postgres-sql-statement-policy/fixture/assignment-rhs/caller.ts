import type { Pool } from 'pg'

declare function makePool(result: unknown): Pool

export function run(c: { db: Pool }) {
  c.db = makePool(c.db.query('TRUNCATE original_pool'))
  c.db.query('TRUNCATE after_replacement')
}

export function defaults(c: { db: Pool }) {
  ;[c.db = makePool(c.db.query('TRUNCATE default_pool'))] = [undefined]
  c.db.query('TRUNCATE replaced_default')
}

export function destructure(c: { db: Pool }) {
  ;({ db: c.db } = { db: makePool(c.db.query('TRUNCATE object_rhs')) })
  c.db.query('TRUNCATE replaced_object')
}

export function wrapped(c: { db: Pool }) {
  (c.db as Pool) = makePool(c.db.query('TRUNCATE wrapped_rhs'))
  c.db.query('TRUNCATE replaced_wrapped')
}
