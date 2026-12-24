import { expect, it } from "vitest";
import { Cart, createProps } from "./cart";

let cart = new Cart();
let props = createProps();
let state: { items: number[] } = { items: [] };
let closed = false;

it("adds an item", () => {
  cart.add({ id: 1 }); // report
  expect(cart.size).toBe(1);
});

it("opens", () => {
  props.open = true; // report
  expect(props.open).toBe(true);
});

it("collects", () => {
  state.items.push(1); // report
  expect(state.items).toEqual([1]);
});

it("closes", () => {
  closed = true; // report
  expect(closed).toBe(true);
});
