import { beginTransaction, query as direct, type TransactionQuery } from '@db/psql'

export async function usingOnly() {
  await using owned = await beginTransaction()
  await owned('SELECT id FROM using_only OFFSET 1')
}

export async function plain(borrowed?: TransactionQuery) {
  const owned = await beginTransaction()
  const run = borrowed ?? owned!
  await run('SELECT id FROM plain_join OFFSET 1')
}

export async function both(borrowed?: TransactionQuery) {
  await using owned = borrowed ? undefined : await beginTransaction()
  const run = borrowed ?? owned!
  await run('SELECT id FROM combined OFFSET 1')
}

export function control(borrowed?: TransactionQuery) {
  const run = borrowed!
  run('SELECT id FROM borrowed_only OFFSET 1')
  direct('SELECT id FROM direct_import OFFSET 1')
}

export function alternatives(flag: boolean, options?: { query?: TransactionQuery }) {
  const optional = options?.query ?? direct
  const fallback = options?.query || direct
  const selected = flag ? direct : optional
  optional('SELECT id FROM optional_query OFFSET 1')
  fallback('SELECT id FROM logical_or OFFSET 1')
  selected('SELECT id FROM conditional_query OFFSET 1')
}

export function partial(flag: boolean, unknown: (sql: string) => void, options?: { query?: (sql: string) => void }) {
  const run = flag ? direct : unknown
  const maybe = options?.query ?? direct
  run('SELECT id FROM partial_conditional OFFSET 1')
  maybe('SELECT id FROM partial_fallback OFFSET 1')
}

export function otherArms(flag: boolean, custom: (sql: string) => void, options?: { query?: TransactionQuery }) {
  const left = flag ? custom : direct
  const right = options?.query ?? custom
  const only = options?.query
  left('SELECT id FROM unknown_left OFFSET 1')
  right('SELECT id FROM unknown_right OFFSET 1')
  only?.('SELECT id FROM optional_alone OFFSET 1')
}
