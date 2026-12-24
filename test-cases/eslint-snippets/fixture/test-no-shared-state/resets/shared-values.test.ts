import { beforeEach, describe, expect, it } from "vitest";
import { defaults, readOptions } from "./support";

const users = [{ name: "Ada", tags: ["admin"] }];
const byId = new Map([[1, users[0]]]);

let alias: { theme: string };
let element: { name: string };
let found: { name: string } | undefined;
let listed: { name: string };
let looked: { name: string } | undefined;
let spread: { count: number; items: number[] };
let nestedLiteral: { items: number[] };
let spreadRows: { name: string }[];
let either: { theme: string };
let fallback: { theme: string };
let renamed: { theme: string };
let patched: { items: number[] };
let config: { flag: boolean };
let assigned: { theme: string };
let rebuilt: { theme: string };
let keyed: Record<string, { on: boolean }>;
let inner: { theme: string };

beforeEach(() => {
  alias = defaults;
  element = users[0];
  found = users.find((user) => user.name === "Ada");
  listed = Object.values(users)[0];
  looked = byId.get(1);
  spread = { ...defaults };
  nestedLiteral = { items: defaults.items };
  spreadRows = [...users];
  either = readOptions().dark ? { theme: "dark" } : defaults;
  ({ theme: fallback = defaults } = readOptions());
  const local = defaults;
  renamed = local;
  patched = { items: [] };
  patched.items = defaults.items;
  config = require("./config");
  assigned = Object.assign(defaults, {});
  let next = {};
  next = defaults;
  rebuilt = next;
  keyed = { [readOptions().key]: defaults, other: { on: false } };
  inner = { theme: "light" };
});

it("changes objects that every test shares", () => {
  alias.theme = "dark"; // report
  element.name = "Grace"; // report
  found.name = "Grace"; // report
  listed.name = "Grace"; // report
  looked.name = "Grace"; // report
  spread.items.push(1); // report
  nestedLiteral.items.push(1); // report
  spreadRows[0].name = "Grace"; // report
  either.theme = "blue"; // report
  fallback.theme = "blue"; // report
  renamed.theme = "blue"; // report
  patched.items.push(1); // report
  config.flag = true; // report
  assigned.theme = "blue"; // report
  rebuilt.theme = "blue"; // report
  keyed.first.on = true; // report
  expect(alias.theme).toBe("dark");
});

it("changes a copy that holds shared objects, or the variable", () => {
  spread.count = 2; // report
  nestedLiteral.items = []; // report
  spreadRows.push({ name: "Grace" });
  alias = { theme: "blue" };
  expect(spread.count).toBe(2);
});

describe("a suite that shares again", () => {
  beforeEach(() => {
    inner = defaults;
  });

  it("changes the shared object", () => {
    inner.theme = "dark"; // report
    expect(inner.theme).toBe("dark");
  });
});
