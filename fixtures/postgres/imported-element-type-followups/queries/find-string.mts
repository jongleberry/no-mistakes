import { read } from '@example/db'
import { PROVIDERS } from '../shared/providers.mjs'

export function findAccount(input: string) {
  const provider = PROVIDERS.find(item => item === input)
  if (!provider) return
  return read(`SELECT id FROM ${provider}_accounts ORDER BY id DESC LIMIT 1`)
}
