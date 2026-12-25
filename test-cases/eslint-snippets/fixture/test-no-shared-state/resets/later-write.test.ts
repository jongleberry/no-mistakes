import { beforeEach, describe, expect, it } from "vitest";
import { Cart, makeState } from "./factories";

const sharedList: number[] = [1];
const sharedCart = new Cart();
const sharedState = makeState();
let list: number[] = [];
let cart = new Cart();
let state = makeState();

describe("first suite with its own reset", () => {
  beforeEach(() => {
    list = [];
  });

  it("fills the shared array", () => {
    list = sharedList;
    list.push(1); // report
    expect(list).toBe(sharedList);
  });
});

describe("second suite with its own reset", () => {
  beforeEach(() => {
    list = [];
  });

  it("fills the fresh array", () => {
    list.push(1);
    expect(list).toHaveLength(1);
  });
});

describe("resets to a new instance", () => {
  beforeEach(() => {
    cart = new Cart();
    state = makeState();
  });

  it("adds to the fresh cart", () => {
    cart.add(1);
    cart = sharedCart;
    expect(cart).toBe(sharedCart);
  });

  it("adds to the shared cart", () => {
    cart = sharedCart;
    cart.add(1); // report
    expect(cart).toBe(sharedCart);
  });

  it("adds to the fresh cart, then to the shared one", () => {
    cart.add(1);
    cart = sharedCart;
    cart.add(2); // report
    expect(cart).toBe(sharedCart);
  });

  it("adds to the shared cart on the next pass", () => {
    for (const id of [1, 2]) {
      cart.add(id); // report
      cart = sharedCart;
    }
    expect(cart).toBe(sharedCart);
  });

  it("adds to the shared cart in a helper", () => {
    const add = () => cart.add(1); // report
    cart = sharedCart;
    add();
    expect(cart).toBe(sharedCart);
  });

  it("adds to the fresh cart on the other branch", () => {
    if (cart.size > 0) cart = sharedCart;
    else cart.add(1);
    expect(cart).toBeDefined();
  });

  it("changes the fresh state deeply", () => {
    state.user.name = "a";
    state = sharedState;
    expect(state).toBe(sharedState);
  });

  it("changes the shared state deeply", () => {
    state = sharedState;
    state.user.name = "a"; // report
    expect(state).toBe(sharedState);
  });
});

function addsThenShares() {
  cart.add(1); // report
  cart = sharedCart;
}

describe("runs the same test twice", () => {
  beforeEach(() => {
    cart = new Cart();
  });

  it("adds once", addsThenShares);
  it("adds twice", () => {
    addsThenShares();
    addsThenShares();
  });
});
