import { read } from "@example/db";
import * as db from "@example/db";
import { Queue, client } from "@example/server";
import * as clean from "./clean";
import * as services from "./services";

type Kind = "user" | "team";
type Store = { load(id: string): unknown };
type Given = Record<Kind, { query(id: string): unknown }>;

const stores = {
  user: { load: (id: string) => id, trim: (id: string) => id.trim() },
  team: { load: (id: string) => read(id), trim: (id: string) => id },
};
const modules = { user: clean, team: db };
const mixed = { user: new Queue("user"), team: stores.team };
const deep = { user: { items: stores.user }, team: { items: stores.team } };
const deepMixed = { user: { items: stores.team }, other: new Queue("other") };
const deepVersioned = { user: { items: stores.team }, version: 1 };
const deepCleanMixed = { user: { items: stores.user }, other: new Queue("other"), version: 1 };
const made = { user: { load: makeLoad() }, team: stores.user };
const queues = { user: new Queue("user"), team: new Queue("team") };
const counts = { user: [] as string[], team: [] as string[] };
const cleanStores = { user: stores.user, team: { load: (id: string) => id.trim() } };
const serviceMap = new Map([["user", stores.team]]);
const handlerMap = new Map([["user", (id: string) => read(id)]]);

export async function reportedMethods(
  ids: string[],
  kind: Kind,
  live: boolean,
  given: Given,
  rows: { name: string; query(): void; save(): void }[],
) {
  const store = stores[kind];
  const load = stores[kind].load;
  const optional = stores[kind]?.load;
  for (const id of ids) {
    await stores[kind].load(id); // reported
    await stores[kind]?.load(id); // reported
    await store.load(id); // reported
    await load(id); // reported
    await optional(id); // reported
    await stores[live ? "user" : "team"].load(id); // reported
    await given[kind].query(id); // reported
    await modules[kind].read(id); // reported
    await mixed[kind].load(id); // reported
    await deep[kind].items.load(id); // reported
    await deepMixed[kind].items.load(id); // reported
    await deepVersioned[kind].items.load(id); // reported
    await made[kind].load(id); // reported
    await services[kind].item(id); // reported
    await serviceMap.get(kind)![kind as "load"](id); // reported
  }
  for (let index = 0; index < rows.length; index += 1) {
    rows[index].query(); // reported
  }
  return ids.map(stores[kind].load); // reported
}

export async function quietMethods(
  ids: string[],
  kind: Kind,
  given: Record<Kind, Store>,
  rows: { name: string; save(): void }[],
) {
  const groups: Record<string, string[]> = {};
  for (let index = 0; index < ids.length; index += 1) {
    const id = ids[index];
    stores[kind].trim(id);
    stores.user.load(id);
    cleanStores[kind].load(id);
    await deepCleanMixed[kind].items.load(id);
    await queues[kind].add(id);
    await client[kind].findMany(id);
    counts[kind].push(id);
    (groups[id] ??= []).push(id);
    groups[id].push(id);
    ids[index].trim();
    rows[index].name.trim();
    rows[index].save();
    await given[kind].load(id);
    await handlerMap.get(kind)!(id);
  }
}

function makeLoad(): Store["load"] {
  return (id) => read(id);
}
