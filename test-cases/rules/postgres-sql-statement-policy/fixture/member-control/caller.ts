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

export function deferred(c: { db: Pool }) {
  const run = () => c.db.query('TRUNCATE deferred')
  c.db = fakePool
  run()
}

export function backEdge(c: { db: Pool }, count: number) {
  let first = true
  while (count-- > 0) {
    if (!first) c.db.query('TRUNCATE later_iteration')
    c.db = fakePool
    first = false
  }
}

import type { Context } from './context'

export function imported(c: Context) {
  c.db.query('TRUNCATE before_imported')
  const run = () => c.db.query('TRUNCATE deferred_imported')
  c.db = fakePool
  run()
}
