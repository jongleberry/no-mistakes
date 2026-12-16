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

export function fixed(ids, override) {
  const defaults = { page: 10 };
  const fetch = override ?? fallback;
  for (const id of ids) fetch({ page: defaults.page ?? undefined });
}

function control({ page = load(write) }) {
  return page;
}

export function missing(ids, override) {
  const defaults = { page: null };
  const fetch = override ?? control;
  for (const id of ids) fetch({ page: defaults.page ?? undefined });
}
