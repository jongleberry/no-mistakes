import { beginBoundedTransaction as bounded, other } from './db.mts'

export function forwarded(pool?: unknown) {
  return bounded(5, pool)
}

export function fallback(pool = other) {
  return bounded(5, pool)
}
