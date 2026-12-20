import { query as direct, type TransactionQuery } from '@db/psql'


export function immediate(options: { query?: TransactionQuery }, custom: TransactionQuery) {
  ;(() => {
    const run = options?.query ?? direct
    run('SELECT id FROM completed OFFSET 1')
  })()
  options.query = custom
}

export function repeated(options: { query?: TransactionQuery }, custom: TransactionQuery, count: number) {
  while (count-- > 0) {
    ;(function () {
      const run = options?.query ?? direct
      run('SELECT id FROM repeated OFFSET 1')
    })()
    options.query = custom
  }
}

export function rebound(options: { query?: TransactionQuery }, replacement: { query?: TransactionQuery }, custom: TransactionQuery) {
  const original = options
  const later = () => {
    const run = original?.query ?? direct
    run('SELECT id FROM captured OFFSET 1')
  }
  options.query = ((options?.query ?? direct)('SELECT id FROM rhs OFFSET 1'), options = replacement, custom)
  later()
}

export function current(options: { query?: TransactionQuery }, replacement: { query?: TransactionQuery }, custom: TransactionQuery) {
  options.query = (options = replacement, custom)
  const later = () => {
    const run = replacement?.query ?? direct
    run('SELECT id FROM untouched OFFSET 1')
  }
  later()
}

export function nested(options: { client: { query?: TransactionQuery } }, replacement: { client: { query?: TransactionQuery } }, custom: TransactionQuery) {
  const original = options
  const later = () => {
    const run = original.client?.query ?? direct
    run('SELECT id FROM original_client OFFSET 1')
  }
  options.client = (options = replacement, { query: custom })
  later()
}
