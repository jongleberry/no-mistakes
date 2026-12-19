import { read } from '@example/db'
import type { Provider } from './providers.mts'

export function upper(provider: Provider) {
  return read(`SELECT id FROM ${provider}_accounts ORDER BY id DESC LIMIT 1`)
}
