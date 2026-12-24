import { beforeAll, describe, expect, it } from "vitest";
import { Store } from "./store";

let once: Store;
let ordered: { step: number };

beforeAll(() => {
  once = new Store();
});

it("changes a store that all tests share", () => {
  once.set("a", 1); // report
  expect(once.size).toBe(1);
});

describe.serial("ordered steps", () => {
  beforeAll(() => {
    ordered = { step: 0 };
  });

  it("moves to the next step", () => {
    ordered.step += 1; // report
    expect(ordered.step).toBe(1);
  });
});
