import { read } from "@example/db";

type Kind = "user" | "team";

const loaders = { user: () => read("user"), team: () => read("team") };
const batches = { user: (ids: string[]) => read(ids), team: (ids: string[]) => read(ids) };
const pages = { user: read, team: read };
const KINDS = ["user", "team"] as const;
const labels: Record<Kind, string> = { user: "User", team: "Team" };
const CHUNK = 100;

export async function inlineTuple() {
  for (const kind of ["user", "team"] as const) await loaders[kind]();
}

export async function namedTuple() {
  for (const kind of KINDS) {
    const load = loaders[kind];
    await load();
  }
}

export function tupleMap() {
  return Promise.all(KINDS.map((kind) => loaders[kind]()));
}

export function tupleCallback(kind: Kind) {
  return Promise.all((["a", "b"] as const).map(loaders[kind]));
}

export async function recordKeys() {
  for (const kind of Object.keys(labels)) await loaders[kind as Kind]();
}

export async function chunks(ids: string[], kind: Kind) {
  for (let i = 0; i < ids.length; i += CHUNK) await batches[kind](ids.slice(i, i + CHUNK));
}

export async function keysetPages(initial: string | undefined, kind: Kind) {
  let cursor = initial;
  while (cursor) {
    const rows = await pages[kind]("SELECT id FROM items WHERE id > $1 ORDER BY id LIMIT 100", [cursor]);
    cursor = rows.at(-1)?.id;
  }
}

export async function keysetParameterTable(
  initial: string | undefined,
  table: Record<string, typeof read>,
  kind: string,
) {
  let cursor = initial;
  while (cursor) {
    const rows = await table[kind]("SELECT id FROM items WHERE id > $1 ORDER BY id LIMIT 100", [cursor]);
    cursor = rows.at(-1)?.id;
  }
}

export async function noLoop(kind: Kind) {
  await loaders[kind]();
}

export async function suppressed(ids: string[], kind: Kind) {
  for (const id of ids) {
    // no-mistakes-disable-next-line query-reached-per-item -- bounded repair
    await batches[kind]([id]);
  }
}

export async function neverRuns(ids: string[], kind: Kind) {
  return;
  for (const id of ids) await batches[kind]([id]);
}
