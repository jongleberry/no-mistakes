import { write } from '@example/db'
import { importedProviders } from './exported-metadata.mts'

const providers = [
  { name: 'alpha', table: 'alpha_accounts', mode: 'uuid', weight: 1, deletedAt: null },
  { name: 'beta', table: 'beta_accounts', mode: 'none', weight: 2, deletedAt: null },
  { name: 'gamma', table: 'gamma_accounts', mode: 'default', weight: 3, deletedAt: null },
] as const

export async function insertNestedAlternate(name: string) {
  const p = providers.find(candidate => candidate.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (${p.name === 'beta' ? '' : 'id, '} user_id) VALUES (${p.name === 'beta' ? '' : p.name === 'gamma' ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}

export async function insertNestedConsequent(name: string) {
  const p = providers.find(candidate => candidate.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (${p.name !== 'beta' ? 'id, ' : ''} user_id) VALUES (${p.name !== 'beta' ? (p.name === 'gamma' ? 'DEFAULT,' : 'uuidv7(),') : ''} $1)`,
    [1],
  )
}

export async function insertReversedOperandsAndTemplateLeaf(name: string) {
  const p = providers.find(candidate => candidate.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (${'beta' === p.name ? '' : 'id, '} user_id) VALUES (${'beta' === p.name ? '' : 'gamma' === p.name ? `DEFAULT,` : 'uuidv7(),'} $1)`,
    [1],
  )
}

export async function insertTwoFieldsSameRecord(name: string) {
  const p = providers.find(candidate => candidate.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (${p.name === 'beta' ? '' : 'id, '} user_id) VALUES (${p.name === 'beta' ? '' : p.mode === 'default' ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}

export async function insertImportedProvidersNested(name: string) {
  const p = importedProviders.find(candidate => candidate.name === name)
  if (!p) throw new Error('missing')
  await write(
    `INSERT INTO ${p.table} (${p.name === 'beta' ? '' : 'id, '} user_id) VALUES (${p.name === 'beta' ? '' : p.name === 'gamma' ? 'DEFAULT,' : 'uuidv7(),'} $1)`,
    [1],
  )
}
