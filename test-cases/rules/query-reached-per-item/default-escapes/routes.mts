import { write } from "./db.mjs";
import { pages } from "./pages.mjs";

function load(execute) {
  return pages(execute);
}

export function noop() {
  return load(async () => []);
}

let stored;
function remember(value) { stored = value; }

function fallbackLocal({ page = load(write) }) {
  return page;
}

export function pairedLocal(ids, override) {
  const ready = {};
  const selected = (override ?? ({ fetch: fallbackLocal, page: ready } as const));
  const fetch = selected.fetch;
  for (const id of ids) fetch({ page: selected.page ?? undefined });
}

function fallbackReturn({ page = load(write) }) {
  return page;
}

export function pairedReturn(ids, override) {
  const ready = {};
  const selected = override ?? { fetch: fallbackReturn, page: ready };
  const fetch = selected.fetch;
  for (const id of ids) fetch({ page: selected.page ?? undefined });
  return selected;
}

function fallbackAlias({ page = load(write) }) {
  return page;
}

export function pairedAlias(ids, override) {
  const ready = {};
  const selected = override ?? { fetch: fallbackAlias, page: ready };
  const fetch = selected.fetch;
  for (const id of ids) fetch({ page: selected.page ?? undefined });
  const alias = selected;
  return alias;
}

function fallbackStore({ page = load(write) }) {
  return page;
}

export function pairedStore(ids, override) {
  const ready = {};
  const selected = override ?? { fetch: fallbackStore, page: ready };
  const fetch = selected.fetch;
  for (const id of ids) fetch({ page: selected.page ?? undefined });
  stored = selected;
}

function fallbackHelper({ page = load(write) }) {
  return page;
}

export function pairedHelper(ids, override) {
  const ready = {};
  const selected = override ?? { fetch: fallbackHelper, page: ready };
  const fetch = selected.fetch;
  for (const id of ids) fetch({ page: selected.page ?? undefined });
  remember(selected);
}

export function replay(ids) {
  for (const route of [pairedReturn, pairedAlias, pairedStore, pairedHelper]) {
    const override = route([], null) ?? stored;
    override.page = undefined;
    route(ids, override);
  }
}
