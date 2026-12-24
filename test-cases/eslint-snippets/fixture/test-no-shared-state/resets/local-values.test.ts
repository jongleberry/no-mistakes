import { beforeEach, expect, it } from "vitest";
import { createCart, defaults } from "./support";

const sharedItems: string[] = [];
const sharedRow = { name: "Ada" };

let written: { items: string[] };
let writtenLater: { items: string[] };
let writtenCast: { items: string[] };
let fromContext: { items: string[] };
let getter: { items: string[] };
let picked: { name: string };
let entry: [string, { name: string }];
let table: Record<string, { name: string }>;
let kept = 0;
let nextId = 0;
let chained = 0;
let assigned = 0;

beforeEach((context) => {
  const local = { items: [] as string[] };
  local.items = sharedItems;
  written = local;
  const later = { items: [] as string[] };
  writtenLater = later;
  later.items = sharedItems;
  const cast = { items: [] as string[] };
  (cast as { items: string[] }).items = sharedItems;
  writtenCast = cast;
  context.items = sharedItems;
  fromContext = context;
  getter = {
    get items() {
      return sharedItems;
    },
  };
  [picked] = Object.values({ row: sharedRow });
  entry = Object.entries({ row: sharedRow })[0];
  table = Object.fromEntries([["row", sharedRow]]);
  const prior = kept;
  kept = prior;
  const next = nextId + 1;
  nextId = next;
  const first = chained;
  const second = { value: first };
  chained = second.value;
  let total;
  total = assigned + 1;
  assigned = total;
});

it("changes what the hook did not make new", () => {
  written.items.push("a"); // report
  writtenLater.items.push("a"); // report
  writtenCast.items.push("a"); // report
  fromContext.items.push("a"); // report
  getter.items.push("a"); // report
  picked.name = "Grace"; // report
  entry[1].name = "Grace"; // report
  table.row.name = "Grace"; // report
  kept++; // report
  nextId++; // report
  chained++; // report
  assigned++; // report
  expect(kept).toBe(1);
});

let cleanLocal: { id: number; items: string[] };
let cleanWrite: { items: string[]; theme: string };
let cleanGetter: { count: number; items: string[] };
let cleanPicked: { name: string };
let cleanTable: Record<string, { name: string }>;
let cleanCount = 0;
let cleanCart: { items: string[]; close(): void };

beforeEach(() => {
  const local = { id: 0, items: [] as string[] };
  local.id = 3;
  cleanLocal = local;
  const themed = { items: [] as string[], theme: "" };
  themed.items = ["first"];
  themed.theme = defaults.theme;
  cleanWrite = themed;
  cleanGetter = {
    get count() {
      return this.items.length;
    },
    items: [],
  };
  [cleanPicked] = Object.values({ row: { name: "Ada" } });
  cleanTable = Object.fromEntries([["row", { name: "Ada" }]]);
  const before = cleanCount;
  expect(before).toBeGreaterThanOrEqual(0);
  cleanCount = 0;
  const old = cleanCart;
  old?.close();
  const created = createCart();
  cleanCart = created;
});

it("changes new objects that the hook held in a local or used", () => {
  cleanLocal.items.push("a"); // report
  cleanWrite.items.push("a"); // report
  cleanGetter.items.push("a"); // report
  cleanPicked.name = "Grace"; // report
  cleanTable.row.name = "Grace"; // report
  cleanCount++;
  cleanCart.items.push("a"); // report
  expect(cleanCount).toBe(1);
});
