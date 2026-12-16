import { write } from './db.mjs';
import { pages } from './pages.mjs';

function load(execute: typeof write) { return pages(execute); }
export function noop() { return load(async () => []); }
function uncertain(page = load(write)) { return page; }
function missing(page = load(write)) { return page; }
function supplied(page = load(write)) { return page; }

export function run(ids: number[], args: (Promise<void> | undefined)[], override?: () => Promise<void>) {
  const maybe = override ?? uncertain.bind(null, ...args);
  const yes = override ?? missing.bind(null, undefined);
  const no = override ?? supplied.bind(null, Promise.resolve());
  for (const id of ids) {
    maybe();
    yes();
    no();
  }
}
