import { query as direct, type TransactionQuery } from '@db/psql'

export function effects(options: { query?: TransactionQuery }, custom: TransactionQuery) {
  ;[options.query = custom] = []
  const changed = options?.query ?? direct
  changed('SELECT id FROM changed OFFSET 1')
  delete options.query
  const deleted = options?.query ?? direct
  deleted('SELECT id FROM deleted OFFSET 1')
}

export function rebound(options: { query?: TransactionQuery }, replacement: { query?: TransactionQuery }, custom: TransactionQuery) {
  options.query = (options = replacement, custom)
  const later = () => {
    const run = options?.query ?? direct
    run('SELECT id FROM rebound OFFSET 1')
  }
  later()
}

export function computed(options: { query?: TransactionQuery }, custom: TransactionQuery) {
  options['query'] = custom
}
