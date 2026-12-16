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

function control({ page = load(write) }) {
  return page;
}

export function independent(ids, override, other) {
  const selected = override ?? { fetch: control, page: {} };
  const input = other ?? { page: undefined };
  const fetch = selected.fetch;
  for (const id of ids) fetch({ page: input.page ?? undefined });
}

function changed({ page = load(write) }) {
  return page;
}

export function mutated(ids, override) {
  const ready = {};
  const selected = override ?? { fetch: changed, page: ready };
  const fetch = selected.fetch;
  selected.page = undefined;
  for (const id of ids) fetch({ page: selected.page ?? undefined });
}
