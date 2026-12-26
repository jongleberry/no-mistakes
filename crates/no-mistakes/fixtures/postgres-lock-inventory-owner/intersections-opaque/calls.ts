import { write, type QueryOptions, type QueryExecutor as Run } from '@db/psql'

export function erased(run: Run & any) {
  return run('SELECT id FROM erased FOR UPDATE')
}

export function uncertain(client: unknown & Run) {
  return client.query('SELECT id FROM uncertain FOR UPDATE')
}

export function impossible(options: Readonly<QueryOptions & (never)>) {
  const run = options.query ?? write
  return run('SELECT id FROM impossible FOR UPDATE')
}

export function destructured({ run }: { run: Run & any }) {
  return run('SELECT id FROM destructured FOR UPDATE')
}

export function nested({ run }: { run: Run } & unknown) {
  return run('SELECT id FROM nested FOR UPDATE')
}

export function unrelated(run: Other & any) {
  return run('SELECT id FROM unrelated FOR UPDATE')
}

export function overlap({ run }: { run: Run } & { run: any }) {
  return run('SELECT id FROM overlap FOR UPDATE')
}

type Opaque = any
export type Indirect = Opaque
export function aliased(run: Run & Indirect) {
  return run('SELECT id FROM aliased FOR UPDATE')
}

type Identity<T> = T
export function substituted(run: Run & Identity<any>) {
  return run('SELECT id FROM substituted FOR UPDATE')
}

type Extra = { run: any }
export function hiddenField({ run }: { run: Run } & Extra) {
  return run('SELECT id FROM hidden_field FOR UPDATE')
}

export function typeParameter<T>(run: Run & T) {
  return run('SELECT id FROM type_parameter FOR UPDATE')
}

export function indexed(run: Run & Extra['run']) {
  return run('SELECT id FROM indexed FOR UPDATE')
}

import type { ImportedOpaque } from './opaque-types'
export function imported(run: Run & ImportedOpaque) {
  return run('SELECT id FROM imported FOR UPDATE')
}

export function override(client: Run & { query: any }) {
  return client.query('SELECT id FROM overridden FOR UPDATE')
}
