import type { TransactionQuery } from '@example/db'

declare function dynamicClause(): string

const providers = ['alpha', 'beta', 'gamma'] as const
type Provider = (typeof providers)[number]

const metaProviders = [
  { name: 'alpha', table: 'alpha_accounts', retentionDays: 30 },
  { name: 'beta', table: 'beta_accounts', retentionDays: 60 },
  { name: 'gamma', table: 'gamma_accounts', retentionDays: 90 },
] as const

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

export async function abstainFindLookupKeyCondition(
  query: TransactionQuery,
  name: string,
  now: Date,
) {
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const scope = name === 'gamma' ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${p.table} WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainDerivedFromLookupKeyCondition(
  query: TransactionQuery,
  name: string,
  now: Date,
) {
  const isGamma = name === 'gamma'
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const scope = isGamma ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${p.table} WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainFilterSelectingOperandCondition(
  query: TransactionQuery,
  excluded: string,
  provider: Provider,
  now: Date,
) {
  const remaining = providers.filter(c => c !== excluded)
  void remaining
  const scope = excluded === 'gamma' ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainParamDefaultReadsProvider(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  flag = provider === 'gamma',
) {
  const scope = flag ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainParamDefaultReadsLookupKey(
  query: TransactionQuery,
  name: string,
  now: Date,
  flag = name === 'gamma',
) {
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const scope = flag ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${p.table} WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainParamDefaultReadsRow(
  query: TransactionQuery,
  name: string,
  now: Date,
) {
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const run = (flag = p.name === 'gamma') => {
    const scope = flag ? 'AND tenant_id = $2' : ''
    return query(
      `SELECT id FROM ${p.table} WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
      [now],
    )
  }
  return run()
}

export async function abstainAssignedUnderProviderIf(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
) {
  let enabled = false
  if (provider === 'gamma') {
    enabled = true
  }
  const scope = enabled ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainAssignedUnderLookupKeyIf(
  query: TransactionQuery,
  name: string,
  now: Date,
) {
  let enabled = false
  if (name === 'gamma') {
    enabled = true
  }
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const scope = enabled ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${p.table} WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function abstainAssignedUnderRowSwitch(
  query: TransactionQuery,
  name: string,
  now: Date,
) {
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  let enabled = false
  switch (p.name) {
    case 'gamma':
      enabled = true
      break
  }
  const scope = enabled ? 'AND tenant_id = $2' : ''
  return query(
    `SELECT id FROM ${p.table} WHERE updated_at < $1::timestamptz ${scope} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}
