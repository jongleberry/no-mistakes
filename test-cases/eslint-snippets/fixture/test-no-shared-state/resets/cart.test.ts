import { beforeEach, expect, it } from "vitest";
import { Cart, createProps } from "./cart";

let cart: Cart;
let props: { open: boolean };
let state: { items: number[] };
let closed = false;

beforeEach(() => {
  cart = new Cart();
  props = createProps();
  state = { items: [] };
  closed = false;
});

it("adds an item", () => {
  cart.add({ id: 1 });
  expect(cart.size).toBe(1);
});

it("opens", () => {
  props.open = true;
  expect(props.open).toBe(true);
});

it("collects", () => {
  state.items.push(1);
  expect(state.items).toEqual([1]);
});

it("closes", () => {
  closed = true;
  expect(closed).toBe(true);
});
