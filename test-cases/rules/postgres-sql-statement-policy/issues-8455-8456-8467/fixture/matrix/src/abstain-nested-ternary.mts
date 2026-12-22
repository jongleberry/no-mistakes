import { write } from '@example/db'

declare function dynamicExpr(): string
declare function expose(value: unknown): void

const providers = [
  { name: 'alpha', table: 'alpha_accounts' },
  { name: 'beta', table: 'beta_accounts' },
  { name: 'gamma', table: 'gamma_accounts' },
] as const

export async function abstainCrossRecordNested(nameA: string, nameB: string) {
  const p = providers.find(c => c.name === nameA)
  if (!p) throw new Error('missing')
  const q = providers.find(c => c.name === nameB)
  if (!q) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (id, user_id) VALUES (${p.name === 'beta' ? 'DEFAULT,' : q.name === 'gamma' ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}

export async function abstainMixedUnknownCondition(name: string, flag: boolean) {
  const p = providers.find(c => c.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (id, user_id) VALUES (${p.name === 'beta' ? 'DEFAULT,' : flag ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}

export async function abstainDynamicLeaf(name: string) {
  const p = providers.find(c => c.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (id, user_id) VALUES (${p.name === 'beta' ? 'DEFAULT,' : p.name === 'gamma' ? 'DEFAULT,' : dynamicExpr()} $1)`,
    [1],
  )
}

export async function abstainNonStrictComparison(name: string) {
  const p = providers.find(c => c.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (id, user_id) VALUES (${p.name == 'beta' ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}

export async function abstainExtractedDomainConst(name: string) {
  const p = providers.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const idVal = p.name === 'beta' ? '' : p.name === 'gamma' ? 'DEFAULT,' : 'uuidv7(),'
  await write(`INSERT INTO ${p.table} (id, user_id) VALUES (${idVal} $1)`, [1])
}

export async function abstainEscapedRecordNested(name: string) {
  const p = providers.find(c => c.name === name)
  if (!p) throw new Error('missing')
  expose(p)
  await write(
    `INSERT INTO ${p.table} (${p.name === 'beta' ? '' : 'id, '} user_id) VALUES (${p.name === 'beta' ? '' : p.name === 'gamma' ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}

export async function abstainUnrecognizedTestShape(name: string) {
  const p = providers.find(c => c.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (id, user_id) VALUES (${p.name.trim() === 'beta' ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}
