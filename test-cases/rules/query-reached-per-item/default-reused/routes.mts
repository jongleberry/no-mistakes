import { write } from "./db.mjs";
import { pages } from "./pages.mjs";

function load(execute) {
  return pages(execute);
}

export function noop() {
  return load(async () => []);
}

function fallback({ page = load(write) }) {
  return page;
}

export function paired(ids, override) {
  const ready = {};
  const selected = override ?? { fetch: fallback, page: ready };
  const fetch = selected.fetch;
  for (const id of ids) fetch({ page: selected.page ?? undefined });
}

export const legacy = (ids) => paired(ids, { fetch: fallback });
