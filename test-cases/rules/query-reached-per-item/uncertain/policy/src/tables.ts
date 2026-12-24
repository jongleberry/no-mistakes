import { read } from "@example/db";
import formats, { logger, patched, stores } from "./shared-tables";

type Row = { kind: "price" | "label"; value: string };

const formatters = {
  price: (row: Row) => `$${row.value}`,
  label(row: Row) {
    return row.value.trim();
  },
  plain: String,
  none: null,
};

const loaders = {
  item: (id: string) => read(id),
  async list(id: string) {
    return read(id);
  },
};

const mixed = { raw: (id: string) => id, stored: read };

export function cleanLocal(rows: Row[]) {
  return rows.map((row) => formatters[row.kind](row));
}

export function cleanImported(rows: Row[], level: "info" | "warn") {
  for (const row of rows) {
    logger[level](row.value);
    formats["upper" as "upper"](row.value);
  }
  return rows.map((row) => formats[row.kind as "upper"](row.value));
}

export async function namedLookup(ids: string[], kind: "item" | "list") {
  for (const id of ids) {
    const load = loaders[kind];
    await load(id);
  }
}

export async function guardedLookup(ids: string[], kind: "item" | "list") {
  const load = stores[kind] ?? undefined;
  for (const id of ids) {
    if (load) await load(id);
  }
}

export async function reference(ids: string[], kind: "raw" | "stored") {
  for (const id of ids) {
    await mixed[kind](id);
  }
}

export function importedCallback(ids: string[], kind: "item" | "list") {
  return ids.map(stores[kind]);
}

export function parameterTable(rows: Row[], table: Record<string, (row: Row) => string>) {
  return rows.map((row) => table[row.kind](row));
}

export function changedTable(rows: Row[]) {
  return rows.map((row) => patched[row.kind as "item"](row.value));
}

export function spreadTable(rows: Row[]) {
  const all = { ...formatters };
  return rows.map((row) => all[row.kind](row));
}

export async function methodsOnly(ids: string[], kind: "one") {
  const writers = {
    async one(id: string) {
      return read(id);
    },
  };
  for (const id of ids) {
    await writers[kind](id);
  }
}

export async function declaredBelow(ids: string[], kind: "one") {
  for (const id of ids) {
    await later[kind](id);
  }
}

const later = { one: fetchOne };

function fetchOne(id: string) {
  return read(id);
}

const assigned = { one: (id: string) => id };
Object.assign(assigned, { one: (id: string) => read(id) });

// Known limit: a function that receives the table is not followed.
const handedOut = { one: (id: string) => id };
register(handedOut);

declare function register(table: Record<string, (id: string) => unknown>): void;

export async function assignedInto(ids: string[], kind: "one") {
  for (const id of ids) {
    await assigned[kind](id);
  }
}

export async function handedToAFunction(ids: string[], kind: "one") {
  for (const id of ids) {
    await handedOut[kind](id);
  }
}
