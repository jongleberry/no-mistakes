import type { Pool } from 'pg'

const fakePool = { query(_text: string) {} } as unknown as Pool

export function branches(c: { db: Pool }, replace: boolean) {
  if (replace) {
    c.db = fakePool
  } else {
    c.db.query('TRUNCATE opposite_branch')
  }
  c.db.query('TRUNCATE after_join')
}

export function laterLoop(c: { db: Pool }, count: number) {
  c.db.query('TRUNCATE before_loop')
  while (count-- > 0) {
    c.db = fakePool
    c.db.query('TRUNCATE after_loop_write')
  }
}
