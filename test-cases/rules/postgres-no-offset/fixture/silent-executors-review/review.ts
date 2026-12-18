import { query as direct, type TransactionQuery } from '@db/psql'

export function replaced(options: { query?: TransactionQuery }) {
  const before = options?.query ?? direct
  options.query = (() => {}) as unknown as TransactionQuery
  const after = options?.query ?? direct
  before('SELECT id FROM original OFFSET 1')
  after('SELECT id FROM replaced OFFSET 1')
}

export function grouped(borrowed?: TransactionQuery) {
  const alias = direct, run = borrowed ?? alias
  run('SELECT id FROM grouped OFFSET 1')
}

export function mixed(flag: boolean, custom: (sql: string) => void) {
  const run = flag ? direct : custom
  run('TABLE posts OFFSET 10')
}

export function unrelated(flag: boolean) {
  const log = flag ? console.log : console.warn
  log('SELECT id FROM log_message OFFSET 1')
}
