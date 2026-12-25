import { format } from "@example/text";
import * as text from "@example/text";
import createApp from "@example/server";
import formats, { logger } from "./tables";
import { requestLog } from "./request-log";

type Row = { kind: "price" | "label"; value: string };
type Route = { method: "get" | "post"; path: string; run: () => void };
type Finder = { find(where: unknown): unknown; filter(where: unknown): unknown };

const formatters = {
  price: (row: Row) => `$${row.value}`,
  label(row: Row) {
    return row.value.trim();
  },
};
const named = { date: format, count: parseInt, log: console.log, pad: text.pad, none: null };
const app = createApp();
const filters = { active: { active: true }, closed: { active: false } };

export function dataArgument(users: Finder, where: Record<string, object>, kind: string) {
  return users.find(where[kind]);
}

export function dataArguments(teams: Finder[], where: Record<string, object>, kind: string) {
  return teams.map((team) => [team.find(where[kind]), team.filter(filters[kind as "active"])]);
}

export function indexedData(users: Finder, ids: string[]) {
  for (let index = 0; index < ids.length; index += 1) {
    const id = ids[index];
    users.find(id);
  }
}

export function cleanTable(rows: Row[]) {
  return rows.map((row) => formatters[row.kind](row));
}

export function cleanSpread(rows: Row[]) {
  const all = { ...formatters, extra: (row: Row) => row.value };
  return rows.map((row) => all[row.kind](row));
}

export function cleanNames(rows: string[], kind: "date" | "count") {
  return rows.map((row) => named[kind](row));
}

export function cleanImports(rows: Row[], level: "info" | "warn", kind: "upper") {
  for (const row of rows) {
    logger[level](row.value);
    formats[kind](row.value);
    text[kind](row.value);
  }
}

export function literalKeys(items: Element[], on: boolean) {
  const method = on ? "add" : "remove";
  for (const item of items) {
    item.classList[on ? "add" : "remove"]("active");
    item.classList[method]("open");
  }
}

export function namedMethod(rows: string[], level: "log" | "warn", tasks: (() => void)[]) {
  for (let index = 0; index < rows.length; index += 1) {
    rows[index].trim();
    console[level](rows[index]);
    tasks[0]();
    rows[Symbol.iterator]();
  }
}

export function packageRoutes(routes: Route[]) {
  for (const route of routes) app[route.method](route.path, route.run);
}

export function packageLogger(rows: Row[], level: "info" | "warn") {
  for (const row of rows) requestLog[level](row.value);
}
