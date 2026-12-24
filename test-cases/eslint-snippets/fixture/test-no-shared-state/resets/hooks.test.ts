import * as vt from "vitest";
import { Store } from "./store";

const { beforeEach, describe, expect, it } = vt;

let store: Store;
let open = false;
let started: { count: number };
let nested: { count: number };

function resetStore() {
  store = new Store();
}

const resetOpen = () => {
  open = false;
};

beforeEach(resetStore);
beforeEach(resetOpen);

vt.beforeEach(() => {
  started = { count: 0 };
});

it("uses named hooks", () => {
  store.set("a", 1);
  open = true;
  started.count += 1;
  expect(open).toBe(true);
});

describe("nested suite", () => {
  beforeEach(() => {
    nested = { count: 0 };
  });

  it("uses the suite hook", () => {
    nested.count += 1; // report
    expect(nested.count).toBe(1);
  });
});

it("runs outside the suite", () => {
  nested = { count: 1 }; // report
  expect(nested.count).toBe(1);
});
