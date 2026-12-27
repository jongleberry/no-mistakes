import type { PoolClient, TransactionQuery } from 'db'
import { from as stream } from 'pg-copy-streams'

export function open(c: PoolClient, name: string) {
  return c.query(stream(`COPY ${name} (id) FROM STDIN`))
}

export function shadow(c: PoolClient, stream: (input: string) => unknown) {
  return c.query(stream('COPY red (id) FROM STDIN'))
}

export function unsafe(q: TransactionQuery) {
  return q("ALTER SYSTEM SET work_mem = '8MB'")
}
