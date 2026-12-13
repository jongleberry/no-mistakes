import { write } from './db.mjs'

async function pages(query, ids) {
  for (const id of ids) {
    await query(id) // no-mistakes-disable-line query-reached-per-item: ordered page reads
  }
}

async function a(q, x) { return pages(q, x) }
async function b(q, x) { return q(x) }

export async function once(cond, options, x) {
  const q = options.executor ?? write
  return cond ? await a(q, x) : await b(q, x)
}

async function each(fn, ids) {
  for (const id of ids) await fn(id)
}

export async function many(cond, options, x) {
  const q = options.executor ?? write
  return cond ? await each(q, x) : await b(q, x)
}
