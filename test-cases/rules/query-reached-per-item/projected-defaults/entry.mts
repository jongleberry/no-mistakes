import { write } from './db.mjs';
import { pages } from './pages.mjs';

function load(execute: typeof write) { return pages(execute); }
export function noop() { return load(async () => []); }
function fallback(page = load(write)) { return page; }
function missing(page = load(write)) { return page; }

export function entry(ids: number[], options?: { page?: Promise<void> }) {
  const { page = Promise.resolve() } = options ?? {};
  for (const id of ids) fallback(page);
  const { page: raw } = options ?? {};
  for (const id of ids) missing(raw);
}
