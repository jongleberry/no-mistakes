import { query as direct, type TransactionQuery } from '@example/db'
import type { Metadata, Opaque } from './choice-types'

type Options = { query?: TransactionQuery }

export function read(options: Options & Metadata, unsafe: Options & Opaque) {
  direct('SELECT 1')
  const run = options?.query ?? direct
  run('SELECT 2')
  const uncertain = unsafe?.query ?? direct
  uncertain('SELECT 3')
  direct('SELECT 4')
}
