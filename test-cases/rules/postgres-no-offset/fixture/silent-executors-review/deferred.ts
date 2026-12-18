import { query as direct, type TransactionQuery } from '@db/psql'

export function deferred(options: { query?: TransactionQuery }) {
  const captured = options?.query ?? direct
  function later() {
    const run = options?.query ?? direct
    run('SELECT id FROM posts OFFSET 1')
  }
  const nonDb = (text: string) => text.trim()
  options.query = nonDb as unknown as TransactionQuery
  later()
  captured('SELECT id FROM posts OFFSET 2')
}

export function callback(options: { query?: TransactionQuery }, custom: TransactionQuery) {
  const later = () => {
    const run = options?.query ?? direct
    run('SELECT id FROM callbacks OFFSET 1')
  }
  options.query = custom
  later()
}
