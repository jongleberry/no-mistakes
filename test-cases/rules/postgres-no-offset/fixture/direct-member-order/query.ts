import type { TransactionQuery } from '@db/psql'

export function completed(options: { client: TransactionQuery }, custom: TransactionQuery) {
  ;(() => options.client.query('SELECT id FROM completed OFFSET 1'))()
  options.client.query = custom
}

export function repeated(options: { client: TransactionQuery }, custom: TransactionQuery, count: number) {
  while (count-- > 0) {
    ;(() => options.client.query('SELECT id FROM repeated OFFSET 1'))()
    options.client.query = custom
  }
}

export function deferred(options: { client: TransactionQuery }, custom: TransactionQuery) {
  const later = () => options.client.query('SELECT id FROM deferred OFFSET 1')
  options.client.query = custom
  later()
}

export function innerWrite(options: { client: TransactionQuery }, custom: TransactionQuery) {
  ;(function () {
    options.client.query('SELECT id FROM inner_write OFFSET 1')
    options.client.query = custom
  })()
}
