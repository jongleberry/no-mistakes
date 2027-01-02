import type { Source, Context, Run } from 'bridge'
import type { Source as Other } from 'other'

export async function inspect(source: Source, other: Other, box: Context, task: { query: Run }) {
  const real = await source.acquire()
  real.query('TRUNCATE acquired')
  const foreign = await other.acquire()
  foreign.query('TRUNCATE foreign_client')
  box.connection.query('TRUNCATE qualified')
  task.query('TRUNCATE callable')
}

declare function visit<T>(handler: (input: Context) => T): T
declare function shadow<Context>(handler: (input: Context) => void): void
visit(item => item.connection.query('TRUNCATE concrete'))
shadow(value => value.connection.query('TRUNCATE generic'))
