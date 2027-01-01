import type { Pool } from 'pg'
import { beginBoundedTransaction as bounded, shared, other } from './db.mts'

export async function omitted() {
  await using inner = await bounded(5)
}

export async function useDefault() {
  await using inner = await bounded(5, undefined)
}

export async function same() {
  await using inner = await bounded(5, shared)
}

export async function different() {
  await using inner = await bounded(5, other)
}

export async function forwarded(pool: unknown) {
  await using inner = await bounded(5, pool)
}

export function dependent(source: Pool, pool = source) {
  return bounded(5, pool)
}
