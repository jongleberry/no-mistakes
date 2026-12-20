import { read } from '@example/db'
import { WRITTEN_PROVIDERS } from '../shared/written-providers.mjs'

export function findWrittenAccount(input: string) {
  const provider = WRITTEN_PROVIDERS.find(item => item === input)
  if (!provider) return
  return read(`SELECT id FROM ${provider}_accounts ORDER BY id DESC LIMIT 1`)
}
