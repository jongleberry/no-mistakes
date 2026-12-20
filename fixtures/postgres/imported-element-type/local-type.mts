import { read } from '@example/db'

const KINDS = ['alpha', 'beta', 'gamma'] as const
type Kind = (typeof KINDS)[number]

export function newest(kind: Kind) {
  return read(`SELECT id FROM ${kind}_records ORDER BY id DESC LIMIT 1`)
}
