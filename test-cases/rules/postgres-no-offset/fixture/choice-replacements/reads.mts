import { write, type QueryExecutor } from '@db/psql'
import type { Hidden, Options } from './types.mjs'

type Pair = { first?: QueryExecutor; last: QueryExecutor }
type Mixed = { first: (text: string) => void; last: QueryExecutor }

export function local(options: { nested: Pair }, replacement: Mixed) {
  options.nested = replacement
  const run = options.nested.first ?? options.nested.last
  run('SELECT 1 OFFSET 1')
}

export function imported(options: Options, replacement: Mixed) {
  options.nested = replacement
  const run = options.nested.first ?? options.nested.last
  run('SELECT 2 OFFSET 1')
}

export function valid(options: Options, replacement: Pair) {
  options.nested = replacement
  const run = options.nested.first ?? options.nested.last
  run('SELECT 3 OFFSET 1')
}

type Reader = { query: QueryExecutor }
type Opaque = any

export function nullable(a: Reader & (any | null), b: Reader & (unknown | undefined),
  c: Reader & (Opaque | null), d: Reader & (Hidden | null)) {
  ;(a.query ?? write)('SELECT 4 OFFSET 1')
  ;(b.query ?? write)('SELECT 5 OFFSET 1')
  ;(c.query ?? write)('SELECT 6 OFFSET 1')
  ;(d.query ?? write)('SELECT 7 OFFSET 1')
}
