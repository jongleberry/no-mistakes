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

function uncertain({ page = loadBinding(write) }: { page?: unknown }) { return page }
export function fromInput(ids: number[], page: unknown) {
  for (const id of ids) uncertain({ page })
}

async function walk(execute: typeof write) {
  let cursor = 0
  while (true) {
    // This second walk has only one callback source, so direct traces also reach write.
    const rows = await execute(cursor)
    if (rows.length < 100) break
    cursor = rows.at(-1)!.id
  }
}
function load(execute: typeof write) { return walk(execute) }
function read({ page = load(write) }: { page?: unknown }) { return page }
export function mixed(ids: number[]) {
  for (const id of ids) read({})
  for (const id of ids) read({ page: undefined })
  for (const id of ids) read({ page: 0 })
}

function options(flag: boolean) {
  if (flag) return { page: null, cached: true }
  return { page: null, cached: false }
}
function optionalPage(flag: boolean) {
  if (flag) return { page: null, cached: true }
  return { cached: false }
}
function zero([page = loadBinding(write)]: unknown[]) { return page }
function absent([page = loadBinding(write)]: unknown[]) { return page }
function partial({ page = loadBinding(write) }: { page?: unknown }) { return page }
export function selectedFields(ids: number[]) {
  for (const id of ids) supplied(options(id > 0))
  for (const id of ids) partial(optionalPage(id > 0))
  for (const id of ids) zero([0])
  for (const id of ids) absent([undefined])
}

function large({ page = loadBinding(write) }: { page?: unknown }) { return page }
export function bigintPage(ids: number[]) {
  for (const id of ids) large({ page: 0n })
}
