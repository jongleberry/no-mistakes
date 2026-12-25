import { beforeEach, describe, expect, it } from "vitest";

const firstCleared = new Map<string, number>();
const lastCleared = new Map<string, number>();
const bothCleared = new Map<string, number>();

function storesFirst() {
  firstCleared.set("a", 1); // report
  expect(firstCleared.size).toBeGreaterThan(0);
}

function storesLast() {
  lastCleared.set("a", 1); // report
  expect(lastCleared.size).toBeGreaterThan(0);
}

function storesBoth() {
  bothCleared.set("a", 1);
  expect(bothCleared.size).toBe(1);
}

describe("clears the first map", () => {
  beforeEach(() => {
    firstCleared.clear();
    bothCleared.clear();
  });

  it("stores in the first map", storesFirst);
  it("stores in the last map", storesLast);
  it("stores in both", storesBoth);
});

describe("clears the last map", () => {
  beforeEach(() => {
    lastCleared.clear();
    bothCleared.clear();
  });

  it("stores in the first map", storesFirst);
  it("stores in the last map", storesLast);
  it("stores in both", storesBoth);
});

const clearedByName = new Map<string, number>();

function clearByName() {
  clearedByName.clear();
}

function clearsByName() {
  beforeEach(clearByName);

  it("stores after the named hook", () => {
    clearedByName.set("a", 1);
    expect(clearedByName.size).toBe(1);
  });
}

function clearsNothing() {
  it("stores without the hook of the other suite", () => {
    clearedByName.set("b", 1); // report
    expect(clearedByName.has("b")).toBe(true);
  });
}

describe("clears by name", clearsByName);
describe("clears nothing", clearsNothing);
