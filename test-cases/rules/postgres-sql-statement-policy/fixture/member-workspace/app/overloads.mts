import type { PoolClient as Connection } from 'pg'
import type { Unknown } from './missing.mjs'

interface Source {
  take(): Promise<Connection>
  take(done: () => void): void
  same(): Connection
  same(flag?: boolean): Connection
  mixed(): Connection
  mixed(flag?: boolean): unknown
  rest(): Connection
  rest(...args: string[]): unknown
  missing(): Connection
  missing(flag?: boolean): Unknown
  generic(): Connection
  generic<Connection>(): Connection
}

export async function inspect(source: Source, flag: boolean, args: [], other: any) {
  const alias = source
  const client = await alias.take()
  client.query('TRUNCATE alias_client')
  source.same().query('TRUNCATE same_result')
  source.mixed().query('TRUNCATE optional_argument')
  source.rest().query('TRUNCATE rest_argument')
  source.missing().query('TRUNCATE missing_declaration')
  source.generic().query('TRUNCATE generic_shadow')
  const spread = await source.take(...args)
  spread.query('TRUNCATE spread_argument')
  const optional = await source?.take()
  optional.query('TRUNCATE optional_receiver')
  let changed = await source.take()
  changed = other
  changed.query('TRUNCATE changed_client')
  const choice = flag ? await source.take() : other
  choice.query('TRUNCATE conditional_client')
}
