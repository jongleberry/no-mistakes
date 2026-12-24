import { beforeEach, expect, it, vi } from "vitest";
import { Cart, createUser, defaults, merge, product, render, users } from "./support";
import type { Settings, User } from "./support";

const admin = { id: 1, name: "Ada", tags: ["admin"] };

let pushed: User[];
let unshifted: User[];
let spliced: User[];
let filled: User[];
let spreadIn: User[];
let indexed: User[];
let looped: User[];
let eachOf: User[];
let throughLocal: User[];
let throughAlias: User[];
let applied: User[];
let throughHelper: User[];
let mappedOwner: { owner: User }[];
let assigned: Settings;
let mergedIn: Settings;
let defined: { owner: User };
let destructured: { owner: User };
let nested: { items: User[] };
let cart: Cart;

function addAdmin(list: User[], user: User) {
  list.push(user);
}

beforeEach(() => {
  pushed = [];
  pushed.push(admin);
  unshifted = [];
  unshifted.unshift(admin);
  spliced = [createUser()];
  spliced.splice(0, 1, admin);
  filled = new Array(2);
  filled.fill(admin);
  spreadIn = [];
  spreadIn.push(...users);
  indexed = [];
  indexed[0] = admin;
  looped = [];
  for (const user of users) looped.push(user);
  eachOf = [];
  users.forEach((user) => {
    eachOf.push(user);
  });
  const local: User[] = [];
  local.push(admin);
  throughLocal = local;
  throughAlias = [];
  const alias = throughAlias;
  alias.push(admin);
  applied = [];
  Array.prototype.push.apply(applied, users);
  throughHelper = [];
  addAdmin(throughHelper, admin);
  mappedOwner = [{ owner: createUser() }];
  mappedOwner.forEach((row) => {
    row.owner = admin;
  });
  assigned = {} as Settings;
  Object.assign(assigned, defaults);
  mergedIn = {} as Settings;
  merge(mergedIn, defaults);
  defined = {} as { owner: User };
  Object.defineProperty(defined, "owner", { value: admin });
  destructured = { owner: createUser() };
  [destructured.owner] = users;
  nested = { items: [] };
  const { items } = nested;
  items.push(admin);
  cart = new Cart();
  cart.add(product);
});

it("changes shared objects inside the new ones", () => {
  pushed[0].name = "Grace"; // report
  unshifted[0].name = "Grace"; // report
  spliced[0].name = "Grace"; // report
  filled[0].name = "Grace"; // report
  spreadIn[0].name = "Grace"; // report
  indexed[0].name = "Grace"; // report
  looped[0].name = "Grace"; // report
  eachOf[0].name = "Grace"; // report
  throughLocal[0].name = "Grace"; // report
  throughAlias[0].name = "Grace"; // report
  applied[0].name = "Grace"; // report
  throughHelper[0].name = "Grace"; // report
  mappedOwner[0].owner.name = "Grace"; // report
  assigned.fields.push("name"); // report
  mergedIn.fields.push("name"); // report
  defined.owner.name = "Grace"; // report
  destructured.owner.name = "Grace"; // report
  nested.items[0].name = "Grace"; // report
  cart.items[0].quantity = 2; // report
  expect(pushed[0].name).toBe("Grace");
});

it("changes objects that the hook also used", () => {
  pushed.push(createUser());
  assigned.theme = "dark"; // report
  nested.items.push(createUser()); // report
  destructured.owner = createUser(); // report
  cart.owner = "Ada"; // report
  expect(pushed).toHaveLength(2);
});

let cleanRows: User[];
let cleanState: Settings;
let cleanCart: Cart;
let cleanLooped: User[];

beforeEach(() => {
  cleanRows = [];
  cleanRows.push(createUser(), { ...admin });
  cleanRows.sort();
  cleanState = { theme: "light", fields: [] };
  Object.assign(cleanState, { fields: ["name"] });
  addAdmin(cleanRows, createUser());
  cleanLooped = [];
  for (const user of [createUser()]) cleanLooped.push(user);
  cleanCart = new Cart();
  render(cleanCart);
  expect(cleanCart.items).toHaveLength(0);
  vi.spyOn(cleanCart, "save");
});

it("changes objects that the hook filled with new values", () => {
  cleanRows[0].name = "Grace"; // report
  cleanState.fields.push("email"); // report
  cleanLooped[0].name = "Grace"; // report
  cleanCart.items.push({ id: 1, quantity: 1 }); // report
  expect(cleanRows).toHaveLength(3);
});
