import { cloneDeep } from "lodash";
import { afterEach, beforeAll, beforeEach, expect, it } from "vitest";
import { rows } from "./support";
import * as factories from "./support";

const admin = { name: "Ada", tags: [] as string[] };
const defaults = { items: [1] };
const ROLE = "user";

type User = { name: string; tags: string[] };

const getAdmin = () => admin;
const spreadDefaults = () => ({ ...defaults });
const makeState = () => ({ items: [] as number[], role: ROLE });
function makeUser() {
  return { name: "Ada", tags: [] };
}
function makeNamed(name: string) {
  return { name, tags: [] };
}
function makeCached() {
  const user = admin;
  return user;
}
const makeCircular = () => ({ next: makeCircular() });

let list: unknown[];
let user: User;
let state: { user: User };
let users: User[];
let fromGetter: User;
let fromSpread: { items: number[] };
let mapped: User[];
let repeated: User[];
let filled: User[];
let loaded: User;
let fixtures: { user: User };
let named: User;
let cached: User;
let circular: { next: unknown };
let started: User = admin;
let startedOnce: User;

function fill(target: User[]) {
  target.push(admin);
}
function load() {
  loaded = admin;
}

beforeAll(() => {
  startedOnce = admin;
});

beforeEach(() => {
  list = [];
  user = { name: "Ada", tags: [] };
  state = { user: { name: "Ada", tags: [] } };
  users = [];
  fromGetter = getAdmin();
  fromSpread = spreadDefaults();
  mapped = [1, 2].map(() => admin);
  repeated = Array.from({ length: 2 }, () => admin);
  filled = [];
  fill(filled);
  loaded = { name: "Ada", tags: [] };
  load();
  fixtures = jest.requireActual("./fixtures");
  named = makeNamed("Ada");
  cached = makeCached();
  circular = makeCircular();
});

afterEach(() => {
  started = { name: "Ada", tags: [] };
  startedOnce = { name: "Ada", tags: [] };
});

it("takes imported rows", () => {
  list = rows;
  list.push(1); // report
  expect(list).toHaveLength(1);
});

it("takes a shared user", () => {
  user = admin;
  user.name = "Grace"; // report
  expect(user.name).toBe("Grace");
});

it("puts a shared user into new objects", () => {
  state.user = admin;
  state.user.name = "Grace"; // report
  users.push(admin);
  users[0].name = "Grace"; // report
  expect(users).toHaveLength(1);
});

it("hands a new object to code that may fill it", () => {
  Object.assign(state, { user: admin });
  state.user.name = "Grace"; // report
  const [first] = users;
  first.tags = admin.tags;
  users[0].tags.push("new"); // report
  expect(users).toHaveLength(1);
});

it("runs before the first afterEach", () => {
  started.name = "Grace"; // report
  startedOnce.name = "Grace"; // report
  expect(started.name).toBe("Grace");
});

it("changes what functions of this file return or add", () => {
  fromGetter.name = "Grace"; // report
  fromSpread.items.push(1); // report
  mapped[0].name = "Grace"; // report
  repeated[0].name = "Grace"; // report
  filled[0].name = "Grace"; // report
  loaded.name = "Grace"; // report
  fixtures.user.name = "Grace"; // report
  named.name = "Grace"; // report
  cached.name = "Grace"; // report
  circular.next = null; // report
  expect(loaded.name).toBe("Grace");
});

let cleanState: { items: number[]; role: string };
let cleanUser: User;
let cleanCopy: { items: number[] };
let cleanLodash: { items: number[] };
let cleanMap: Map<string, number>;
let cleanImported: User;
let cleanNamespace: User;
let cleanUsers: User[];
let cleanStarted: User = { name: "Ada", tags: [] };

beforeEach(async () => {
  cleanState = makeState();
  cleanUser = makeUser();
  cleanCopy = structuredClone(defaults);
  cleanLodash = cloneDeep(defaults);
  cleanMap = new Map([["one", 1]]);
  cleanImported = await factories.default({ role: ROLE });
  cleanNamespace = factories.makeUser("Ada");
  cleanUsers = [makeUser()];
});

afterEach(() => {
  cleanStarted = { name: "Ada", tags: [] };
});

it("changes only new values", () => {
  cleanState.items.push(1);
  cleanUser.name = "Grace";
  cleanCopy.items.push(1);
  cleanLodash.items.push(1);
  cleanMap.set("two", 2);
  cleanImported.name = "Grace";
  cleanNamespace.name = "Grace";
  cleanStarted.name = "Grace";
  expect(cleanMap.size).toBe(2);
});

it("adds new values", () => {
  cleanUsers.push({ name: "Grace", tags: [] });
  cleanUsers[1].name = "Ada";
  cleanUser = { name: "Grace", tags: [] };
  cleanUser.tags.push("new");
  expect(cleanUsers[1].tags.length).toBe(0);
});

it("takes a shared user in another test", () => {
  cleanUser = admin;
  expect(cleanUser.name).toBe("Ada");
});
