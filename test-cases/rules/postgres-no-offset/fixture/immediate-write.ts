import { query as direct, type TransactionQuery } from '@db/psql'

export function once(options: { query?: TransactionQuery }, custom: TransactionQuery) {
  ;(() => {
    const run = options?.query ?? direct
    run('SELECT id FROM t OFFSET 1')
    options.query = custom
  })()
}

export function repeated(options: { query?: TransactionQuery }, custom: TransactionQuery, count: number) {
  while (count-- > 0) {
    ;(() => {
      const run = options?.query ?? direct
      run('SELECT id FROM repeated OFFSET 1')
      options.query = custom
    })()
  }
}
