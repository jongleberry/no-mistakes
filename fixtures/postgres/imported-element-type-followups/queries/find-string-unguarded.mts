import { read } from '@example/db'
import { PROVIDERS } from '../shared/providers.mjs'

export function findAccountUnguarded(input: string) {
  const provider = PROVIDERS.find(item => item === input)
  return read(`SELECT id FROM ${provider}_accounts ORDER BY id DESC LIMIT 1`)
}
