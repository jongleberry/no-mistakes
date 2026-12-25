import * as barrel from "./barrel";
import * as clean from "./clean";
import * as dirtyDefault from "./module-dirty-default";
import * as extras from "./module-extras";
import * as merged from "./module-merged";
import * as kit from "@example/kit";
import literal from "./literal";
import { kept, shared } from "./shared";
import * as store from "./store";
import { label, write } from "./store";
import { read } from "@example/db";
import { tools } from "@example/kit";
import client from "@example/client";

type Load = (id: string) => unknown;
type Table = Record<string, Load>;

let current: Load = (id) => id;
current = (id) => read(id);

const frozen = Object.freeze({ item: (id: string) => read(id) });
const sealed = Object.seal({ item: (id: string) => id });
const mapped = Object.fromEntries([["item", read]]) as Table;
const getter = {
  get item() {
    return read;
  },
};
const computed = { [`${"it"}em`]: (id: string) => read(id) };
const inherited = { __proto__: frozen, own: (id: string) => id };
const empty: Table = {};
const grown = [(id: string) => id];
grown.push((id) => read(id));
const opened = openTable();
const queryKey = { query: (id: string) => id };
const queryData = { query: "select", trim: (id: string) => id.trim() };
const mixed = Object.freeze({ title: "Items", max: 5, deep: { on: true, trim: queryData.trim }, trim: queryData.trim });
const batchKey = { readMany: (id: string) => read(id) };
const written = { save: write };
const labels = { save: label };
const moving = { item: current };
const nested = { users: { item: (id: string) => id }, teams: { item: (id: string) => read(id) } };

export function objects(ids: string[], kind: "item", key: string) {
  for (const id of ids) {
    frozen[kind](id); // reported
    sealed[kind](id);
    mapped[key](id); // reported
    getter[kind](id); // reported
    computed[key](id); // reported
    inherited[key as "own"](id); // reported
    empty[key](id); // reported
    moving[kind](id); // reported
    nested.teams[kind](id); // reported
    nested.users[kind](id);
    nested["users"][kind](id);
  }
}

export function names(ids: string[], kind: string, index: number) {
  for (const id of ids) {
    grown[index](id); // reported
    queryKey[kind as "query"](id); // reported
    queryData[kind as "trim"](id);
    mixed[kind as "trim"](id);
    mixed.deep[kind as "trim"](id);
    batchKey[kind as "readMany"](id);
    written[kind as "save"](id); // reported
    labels[kind as "save"](id);
  }
}

export function modules(ids: string[], kind: string) {
  for (const id of ids) {
    store[kind as "write"](id); // reported
    clean[kind as "trim"](id);
    extras[kind as "trim"](id);
    extras[kind as "Label"].trim(id);
    merged[kind as "User"].load(id); // reported
    merged[kind as "run"](id); // reported
    dirtyDefault[kind as "trim"](id); // reported
    barrel[kind as "write"](id); // reported
    literal[kind as "item"](id); // reported
    shared[kind](id); // reported
    kept[kind](id);
    client[kind](id);
    kit[kind](id); // reported
    kit[id ? "open" : "close"](id);
    tools[id ? "open" : "save"](id); // reported
    globalThis[kind as "alert"](id); // reported
    process[kind as "exit"](id as never);
  }
}

export function arms(ids: string[], kind: string, on: boolean) {
  const local: Table = { item: (id) => id };
  const key = on ? "item" : "other";
  for (const id of ids) {
    (opened ?? local)[kind](id); // reported
    (local[kind] || ((value: string) => read(value)))(id); // reported
    (on && local[kind])?.(id);
    (local[key] ?? label)(id);
    (on ? local[kind] : console[kind as "log"])(id);
    (on ? local[kind] : query)(id); // reported
    (on ? local[kind] : clean.trim)(id);
  }
}

declare function query(id: string): unknown;
declare function openTable(): Table;

export class Service {
  handlers: Table = {};

  run(ids: string[], kind: string) {
    ids.forEach((id) => this.handlers[kind](id)); // reported
    ids.forEach(this.handlers[kind]); // reported
    ([1, 2] as const).forEach(() => this.handlers[kind]("a"));
  }
}

export function constArrays(kind: string) {
  const items = ["a", "b"].concat(kind);
  for (const [name] of Object.entries(opened)) opened[name](kind); // reported
  return items.map(clean[kind as "trim"]);
}

export function receivers(ids: string[], names: ReadonlyArray<string>, kind: string) {
  const all = opened;
  const listed = [kind];
  let later: string[] = [];
  later = names.concat(ids);
  return [
    ids.map(all[kind]), // reported
    names.filter(all[kind]), // reported
    listed.some(all[kind]), // reported
    later.map(all[kind]), // reported
    ids.map((id) => all[kind](id)), // reported
    ["a", "b", kind].map(all[kind]), // reported
  ];
}

export function repositories(ids: string[], repo: Repository, kind: string) {
  const all = opened;
  const ids2 = new Repository();
  return [repo.find(all[kind]), repo.map(all[kind]), ids2.filter(all[kind]), ids.concat(kind)];
}

declare class Repository {
  find(where: unknown): unknown;
  filter(where: unknown): unknown;
  map(where: unknown): unknown;
}

declare class LocalRepo {
  trim(): void;
}

declare const input: string;
declare function makeRepos(): LocalRepo[];
declare function makeRouter(): any;

export function plainLocalValues(
  method: "trim" | "toISOString",
  typedParam: string,
  router: any,
) {
  const names = ["a", "b"];
  const dates = [new Date()];
  const keys = Object.keys(opened);
  const csv = "a,b";
  names.map((name) => name[method as "trim"]());
  for (const name of names) name[method as "trim"]();
  [new Date()].map((d) => d[method as "toISOString"]());
  dates.map((d) => d[method as "toISOString"]());
  keys.map((name) => name[method as "trim"]());
  Object.keys(opened).map((name) => name[method as "trim"]());
  Object.keys(opened).slice(1).map((name) => name[method as "trim"]());
  Object.getOwnPropertyNames(opened).map((name) => name[method as "trim"]());
  "a,b".split(",").map((name) => name[method as "trim"]());
  `${input},x`.split(",").map((name) => name[method as "trim"]());
  csv.split(",").map((name) => name[method as "trim"]());
  input.split(",").map((name) => name[method as "trim"]());
  input.trim().split(",").map((name) => name[method as "trim"]());
  input.match(/\w+/)!.map((name) => name[method as "trim"]());
  String(opened).split(",").map((name) => name[method as "trim"]());
  typedParam.split(",").map((name) => name[method as "trim"]());
  for (const name of Object.keys(opened)) name[method as "trim"]();
  [new LocalRepo()].map((r) => r[method as "trim"]()); // reported
  makeRepos().map((r) => r[method as "trim"]()); // reported
  for (const h of router.match(input)) h[method](); // reported
  router.match(input).map((h: any) => h[method]()); // reported
  for (const h of kit.match(input)) h[method](); // reported
  kit.split(input).map((h: any) => h[method]()); // reported
  for (const h of makeRouter().match(input)) h[method](); // reported
  makeRouter().split(",").map((h: any) => h[method]()); // reported
}
