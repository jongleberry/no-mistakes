import { read } from 'db'
import {
  build,
  buildConditional,
  buildDynamic,
  buildOpenSpread,
  buildPlainString,
} from './issue-8543-build.mts'

export async function report() {
  const query = build()
  return read(query.text, query.values)
}

export async function reportConditional(flag: boolean) {
  const query = buildConditional(flag)
  return read(query.text, query.values)
}

function buildLocal() {
  return { text: 'SELECT id FROM accounts', values: [] }
}

export async function reportLocal() {
  const query = buildLocal()
  return read(query.text, query.values)
}

// Losing twin 1: let binding
export async function reportLet() {
  let query = build()
  return read(query.text, query.values)
}

// Losing twin 2: mutated text property
export async function reportMutated() {
  const query = build()
  query.text = 'ALTER SYSTEM SET work_mem = 1'
  return read(query.text, query.values)
}

// Losing twin 3: passed on to external helper
declare function mutate(q: unknown): void
export async function reportEscaped() {
  const query = build()
  mutate(query)
  return read(query.text, query.values)
}

// Losing twin 4: dynamic SQL in builder
export async function reportDynamic(table: string) {
  const query = buildDynamic(table)
  return read(query.text, query.values)
}

// Losing twin 5: open spread after text in builder
export async function reportOpenSpread(extra: Record<string, unknown>) {
  const query = buildOpenSpread(extra)
  return read(query.text, query.values)
}

// Losing twin 6: builder returns plain string (no .text)
export async function reportPlainString() {
  const query = buildPlainString() as unknown as { text: string; values: unknown[] }
  return read(query.text, query.values)
}
