import { read } from '@example/db'
import type { Provider } from '../shared/barrel.mjs'

export function scopedAccount(provider: Provider) {
  return read(`SELECT id FROM ${provider}_accounts ORDER BY id DESC LIMIT 1`)
}
