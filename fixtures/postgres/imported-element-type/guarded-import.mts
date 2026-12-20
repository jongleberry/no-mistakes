import { read } from '@example/db'
import type { Kind } from './kinds.mts'

export function inside(kind: Kind) {
  if (kind === 'alpha') {
    return read(`SELECT id FROM ${kind}_records ${kind === 'beta' ? 'OFFSET 1' : 'LIMIT 1'}`)
  }
}

export function afterExit(kind: Kind) {
  if (kind === 'beta') return
  return read(`SELECT id FROM ${kind}_records ${kind === 'beta' ? 'OFFSET 1' : 'LIMIT 1'}`)
}

export function independent(kind: Kind, other: Kind) {
  if (other === 'alpha') {
    return read(`SELECT id FROM ${kind}_records ${kind === 'beta' ? 'OFFSET 1' : 'LIMIT 1'}`)
  }
}

export function impossible(kind: Kind) {
  if (kind === 'missing') {
    return read(`SELECT id FROM ${kind}_records ${kind === 'beta' ? 'OFFSET 1' : 'LIMIT 1'}`)
  }
}

export function byCase(kind: Kind) {
  switch (kind) {
    case 'alpha':
      return read(`SELECT id FROM ${kind}_records ${kind === 'beta' ? 'OFFSET 1' : 'LIMIT 1'}`)
    case 'beta':
      return read(`SELECT id FROM ${kind}_records ${kind === 'beta' ? 'OFFSET 1' : 'LIMIT 1'}`)
  }
}
