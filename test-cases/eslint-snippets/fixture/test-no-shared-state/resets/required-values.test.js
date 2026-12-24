const { beforeEach, expect, it } = require("vitest");
const { Cart, makeOrder } = require("./factories");
const makeUser = require("./make-user");
const models = require("./models");
const store = require("./store");
const users = require("./users");

let state;
let user;
let model;
let nested;
let taken;

beforeEach(() => {
  state = store.getState();
  user = users.find((item) => item.id === 1);
  model = new models.User();
  nested = { current: store.getState() };
  taken = {};
});

it("changes what a required object returns", () => {
  state.count = 1; // report
  user.name = "Grace"; // report
  model.name = "Grace"; // report
  nested.current.count = 1; // report
  expect(state.count).toBe(1);
});

it("takes the state of a required store", () => {
  taken = store.getState();
  taken.count = 1; // report
  expect(taken.count).toBe(1);
});

let cleanUser;
let cleanOrder;
let cleanCart;

beforeEach(() => {
  cleanUser = makeUser();
  cleanOrder = makeOrder({ total: 1 });
  cleanCart = new Cart([]);
});

it("changes what a required function or class makes", () => {
  cleanUser.name = "Grace";
  cleanOrder.total = 2;
  cleanCart.size = 1;
  expect(cleanUser.name).toBe("Grace");
});
