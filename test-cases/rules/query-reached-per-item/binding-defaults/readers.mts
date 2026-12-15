import { write } from './db.mjs'
import { pages } from './pages.mjs'

function loadBinding(execute: typeof write) { return pages(execute) }
function fetchPage({ page = loadBinding(write) }: { page?: unknown }) { return page }

export function defaults(ids: number[]) {
  for (const id of ids) fetchPage({})
  for (const id of ids) fetchPage({ page: undefined })
  for (const id of ids) fetchPage({ page: 1 })
  fetchPage({})
}

function nested({ opts: { page: result = loadBinding(write) } }: { opts: { page?: number } }) {
  return result
}

export function nestedDefaults(ids: number[]) {
  for (const id of ids) nested({ opts: {} })
  for (const id of ids) nested({ opts: { page: 1 } })
}
export function once() { return loadBinding(async () => []) }

function supplied({ page = loadBinding(write) }: { page?: unknown }) { return page }
function missing({ page = loadBinding(write) }: { page?: unknown }) { return page }
function single({ page = loadBinding(write) }: { page?: unknown }) { return page }

export function controls(ids: number[]) {
  for (const id of ids) supplied({ page: 1 })
  for (const id of ids) missing({ page: undefined })
  single({})
}

function pair({
  cached = loadBinding(write),
  fresh = loadBinding(write),
}: { cached?: unknown, fresh?: unknown }) { return [cached, fresh] }

function tuple([page = loadBinding(write)]: unknown[]) { return page }

export function select(ids: number[]) {
  for (const id of ids) pair({ cached: null })
  for (const id of ids) tuple([])
}

function omitted({ page = loadBinding(write) }: { page?: unknown } = {}) { return page }
function explicit({ page = loadBinding(write) }: { page?: unknown } = {}) { return page }
function inner({ opts: { page = loadBinding(write) } = {} }: { opts?: { page?: unknown } }) {
  return page
}
function cached({ page = loadBinding(write) }: { page?: unknown } = { page: null }) { return page }

export function fallbacks(ids: number[]) {
  for (const id of ids) omitted()
  for (const id of ids) explicit(undefined)
  for (const id of ids) inner({})
  for (const id of ids) cached()
}
