import * as db from "@example/db";
import { read } from "@example/db";
import { makeLoader } from "./factory";
import { patched, stores } from "./tables";

type Load = (id: string) => unknown;

const plain = { raw: (id: string) => id, short: (id: string) => id.slice(0, 4) };
const listed = { raw: (id: string) => id, item: (id: string) => read(id) };
const named = { raw: plain.raw, item: read };
const methods = {
  async item(id: string) {
    return fetchOne(id);
  },
};
const areas = { users: plain, teams: listed };
const steps = [(id: string) => id, fetchOne];
const queued: Load[] = [];
queued.push((id) => read(id));

function fetchOne(id: string) {
  return read(id);
}

export async function listedTable(ids: string[], kind: "raw" | "item") {
  for (const id of ids) await listed[kind](id);
}

export async function namedMembers(ids: string[], kind: "raw" | "item") {
  for (const id of ids) await named[kind](id);
}

export function methodTable(ids: string[], kind: "item") {
  return ids.map((id) => methods[kind](id));
}

export function callback(ids: string[], kind: "raw" | "item") {
  return ids.map(listed[kind]);
}

export async function importedTable(ids: string[], kind: "item" | "label") {
  for (const id of ids) await stores[kind](id);
}

export async function changedTable(ids: string[], kind: "item") {
  for (const id of ids) await patched[kind](id);
}

export async function nullishFallback(ids: string[], kind: "raw") {
  for (const id of ids) await (plain[kind] ?? read)(id);
}

export async function eitherArm(ids: string[], kind: "raw", all: boolean) {
  for (const id of ids) await (all ? plain[kind] : fetchOne)(id);
}

export async function alias(ids: string[], kind: "raw" | "item") {
  for (const id of ids) {
    const load = listed[kind];
    await load(id);
  }
}

export async function guardedAlias(ids: string[], kind: string) {
  const load = plain[kind as "raw"] ?? read;
  for (const id of ids) {
    if (load) await load(id);
  }
}

export async function optionalCall(ids: string[], kind: string) {
  for (const id of ids) await opened[kind]?.(id);
}

export async function spreadTable(ids: string[], kind: "raw" | "item" | "extra") {
  const all = { ...listed, extra: (id: string) => id };
  for (const id of ids) await all[kind](id);
}

export async function nestedTable(ids: string[], area: "users" | "teams", kind: "raw") {
  for (const id of ids) await areas[area][kind](id);
}

export async function packageTable(ids: string[], kind: "read" | "close") {
  for (const id of ids) await db[kind](id);
}

export async function literalKeys(ids: string[], live: boolean) {
  for (const id of ids) await db[live ? "read" : "close"](id);
}

export async function arrayTable(id: string) {
  for (let index = 0; index < steps.length; index += 1) await steps[index](id);
}

export async function filledArray(id: string) {
  for (let index = 0; index < queued.length; index += 1) await queued[index](id);
}

export async function unknownMember(ids: string[], kind: "raw" | "made") {
  const table = { raw: (id: string) => id, made: makeLoader() };
  for (const id of ids) await table[kind](id);
}

export async function itemsInAFiniteLoop(ids: string[]) {
  for (const kind of ["raw", "item"] as const) {
    for (const id of ids) await listed[kind](id);
  }
}

export class Dispatcher {
  constructor(private handlers: Record<string, Load>) {}

  async run(ids: string[], kind: string) {
    for (const id of ids) await this.handlers[kind](id);
  }
}

declare function openTable(): Partial<Record<string, Load>>;
const opened = openTable();
