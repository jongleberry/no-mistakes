import { read } from '@example/db'

const PROVIDERS = ['alpha', 'beta', 'gamma'] as const
type Provider = (typeof PROVIDERS)[number]

export function upper(provider: Provider) {
  return read(`SELECT id FROM ${provider}_accounts ORDER BY id DESC LIMIT 1`)
}
