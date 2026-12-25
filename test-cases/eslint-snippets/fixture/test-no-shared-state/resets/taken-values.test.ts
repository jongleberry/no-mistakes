import { beforeEach, expect, it, vi } from "vitest";
import * as api from "./api";
import { accountsById, admin, createStore, defaults, merge, users, useStore } from "./support";
import type { Settings, Store, User } from "./support";

const FROZEN = Object.freeze([{ id: 1, name: "Ada", tags: ["admin"] }]);
const PAGE_SIZE = 20;

function getAdmin() {
  return admin;
}

const pickFirst = (list: User[]) => list[0];

const lists: Record<string, User[]> = {};
let found: User;
let last: User;
let atIndex: User;
let byId: User;
let frozen: User;
let throughAlias: User;
let belowCopy: User[];
let fromSet: User[];
let sorted: User[];
let reduced: User;
let fromIterator: User;
let fromHelper: User;
let picked: User;
let fromLiteral: User;
let resolved: User;
let proxied: User;
let mocked: typeof api;
let actual: { flag: boolean };
let storeState: { count: number };
let merged: Settings;
let repeated: User[];
let fallback: User;
let store: Store;

beforeEach(async () => {
  found = users.find((user) => user.id === 1)!;
  last = users.findLast((user) => user.id === 1)!;
  atIndex = users.at(0)!;
  byId = accountsById.get(1)!;
  frozen = FROZEN.find((user) => user.id === 1)!;
  const list = users;
  throughAlias = list.find((user) => user.id === 1)!;
  belowCopy = users.filter((user) => user.id > 0);
  fromSet = [...new Set(users)];
  sorted = users.sort();
  reduced = users.reduce((one, other) => (one.id > other.id ? one : other));
  fromIterator = users.values().next().value!;
  fromHelper = getAdmin();
  picked = pickFirst(users);
  fromLiteral = [admin].find((user) => user.id === 1)!;
  resolved = await Promise.resolve(admin);
  proxied = new Proxy(admin, {});
  mocked = vi.mocked(api);
  actual = await vi.importActual("./config");
  storeState = useStore.getState();
  merged = merge(defaults, { theme: "dark" });
  repeated = Array.from({ length: 2 }, () => admin);
  const { owner = admin } = await api.load();
  fallback = owner;
  store = createStore(defaults);
  lists.all = users;
});

it("changes objects that the hook took from elsewhere", () => {
  found.name = "Grace"; // report
  last.name = "Grace"; // report
  atIndex.name = "Grace"; // report
  byId.name = "Grace"; // report
  frozen.name = "Grace"; // report
  throughAlias.name = "Grace"; // report
  belowCopy[0].name = "Grace"; // report
  fromSet[0].name = "Grace"; // report
  sorted.pop(); // report
  reduced.name = "Grace"; // report
  fromIterator.name = "Grace"; // report
  fromHelper.name = "Grace"; // report
  picked.name = "Grace"; // report
  fromLiteral.name = "Grace"; // report
  resolved.name = "Grace"; // report
  proxied.name = "Grace"; // report
  mocked.load = vi.fn(); // report
  actual.flag = true; // report
  storeState.count = 1; // report
  merged.theme = "light"; // report
  repeated[0].name = "Grace"; // report
  fallback.name = "Grace"; // report
  store.settings.fields.push("name"); // report
  expect(found.name).toBe("Grace");
});

let cleanFound: User;
let cleanCopies: User[];
let cleanRows: { id: number; tags: string[] }[];
let cleanSorted: User[];
let cleanClone: Settings;
let cleanJson: Settings;
let cleanMerged: Settings;
let cleanPage: { rows: number[] };
let cleanInput: HTMLInputElement;
let cleanStore: Store;
let cleanSpy: { calls: string[] };

beforeEach(async () => {
  const created = api.createUsers();
  cleanFound = created.find((user) => user.id === 1)!;
  cleanCopies = users.map((user) => ({ ...user, tags: [...user.tags] }));
  cleanRows = Array.from({ length: 3 }, (_, id) => ({ id, tags: [] }));
  cleanSorted = [...users].sort();
  cleanClone = structuredClone(defaults);
  cleanJson = JSON.parse(JSON.stringify(defaults));
  cleanMerged = merge({}, defaults);
  cleanPage = api.createPage(PAGE_SIZE, "name", () => {});
  cleanInput = api.screen.getByLabelText("Name");
  cleanStore = createStore(defaults);
  const [spy] = await Promise.all([api.createSpy()]);
  cleanSpy = spy;
});

it("changes objects that the hook made, or calls the rule cannot read", () => {
  cleanFound.name = "Grace"; // report
  cleanCopies[0].tags.push("new"); // report
  cleanRows[0].tags.push("new"); // report
  cleanSorted.pop(); // report
  cleanClone.fields.push("name");
  cleanJson.fields.push("name"); // report
  cleanMerged.theme = "dark"; // report
  cleanPage.rows.push(1);
  cleanInput.value = "Ada"; // report
  cleanStore.name = "other"; // report
  cleanSpy.calls.push("save"); // report
  expect(cleanSpy.calls).toEqual(["save"]);
});
