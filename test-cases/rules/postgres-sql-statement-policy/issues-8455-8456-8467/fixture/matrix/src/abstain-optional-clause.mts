import type { TransactionQuery } from '@example/db'

declare function dynamicClause(): string

const providers = ['alpha', 'beta', 'gamma'] as const
type Provider = (typeof providers)[number]

const nonConstProviders = ['alpha', 'beta', 'gamma']
type BadProvider = (typeof nonConstProviders)[number]

const providers33 = [
  'p00', 'p01', 'p02', 'p03', 'p04', 'p05', 'p06', 'p07',
  'p08', 'p09', 'p10', 'p11', 'p12', 'p13', 'p14', 'p15',
  'p16', 'p17', 'p18', 'p19', 'p20', 'p21', 'p22', 'p23',
  'p24', 'p25', 'p26', 'p27', 'p28', 'p29', 'p30', 'p31',
  'p32',
] as const

export async function abstainOverCap66(
  query: TransactionQuery,
  provider: (typeof providers33)[number],
  now: Date,
  accountId?: string,
) {
  const filter = accountId ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainOverCapClauses(
  query: TransactionQuery,
  provider: Provider,
  a: boolean,
  b: boolean,
  c: boolean,
  d: boolean,
  e: boolean,
  f: boolean,
  g: boolean,
) {
  const fa = a ? 'AND a = 1' : ''
  const fb = b ? 'AND b = 1' : ''
  const fc = c ? 'AND c = 1' : ''
  const fd = d ? 'AND d = 1' : ''
  const fe = e ? 'AND e = 1' : ''
  const ff = f ? 'AND f = 1' : ''
  const fg = g ? 'AND g = 1' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE true ${fa} ${fb} ${fc} ${fd} ${fe} ${ff} ${fg} ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [],
  )
}

export async function abstainMutableLetFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
) {
  let filter = accountId ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainDynamicArmFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
) {
  const filter = accountId ? dynamicClause() : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainDomainDependentConstFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
) {
  const extra = provider === 'gamma' ? 'AND gamma_flag = true' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${extra} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainLogicalAndUnknown(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
) {
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${accountId && 'AND id = $2::uuid'} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainNonConstProviderUnion(
  query: TransactionQuery,
  provider: BadProvider,
  now: Date,
  accountId?: string,
) {
  const filter = accountId ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainIfElseLetFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
) {
  let filter = ''
  if (accountId) {
    filter = 'AND id = $2::uuid'
  }
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainDestructuringDefaultTaintedFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  opts: { flag?: boolean },
) {
  const { flag = provider === 'gamma' } = opts
  const filter = flag ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainComputedKeyTaintedFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  flags: Record<Provider, boolean>,
) {
  const { [provider]: flag } = flags
  const filter = flag ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainHoistedVarTaintedFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  cond: boolean,
) {
  if (cond) {
    var enabled = provider === 'gamma'
  }
  const filter = enabled ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainReassignedTaintedFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  cond: boolean,
) {
  let enabled = false
  if (cond) {
    enabled = provider === 'gamma'
  }
  const filter = enabled ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainDestructuredAssignTaintedFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  opts: { enabled?: boolean },
) {
  let enabled = false
  ;({ enabled = provider === 'gamma' } = opts)
  const filter = enabled ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}
