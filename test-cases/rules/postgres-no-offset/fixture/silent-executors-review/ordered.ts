import { defaultQuery as direct, type TransactionQuery } from '@db/psql'
import type { Options } from './options'

export function ordered(options: Options, custom: TransactionQuery, flag: boolean) {
  const imported = options?.query ?? direct
  const untouched = flag ? options?.query : direct
  const run = (options.query = custom, flag) ? options?.query : direct
  imported('SELECT id FROM imported OFFSET 1')
  untouched('SELECT id FROM untouched OFFSET 1')
  run('SELECT id FROM posts OFFSET 1')
}
