import { afterEach, beforeAll, beforeEach, describe, expect, it } from "vitest";

const cache = new Map<string, number>();
const names = new Set<string>();
const rows: number[] = [];
const kept: number[] = [];
const once = new Map<string, number>();
const inner = new Map<string, number>();
const outer = new Map<string, number>();
const byName = new Map<string, number>();
const together = new Map<string, number>();
const mixed = new Map<string, number>();
let list: number[] = [];
let count = 0;
let unevenCount = 0;
let concurrentCount = 0;

function clearsBefore() {
  beforeEach(() => {
    cache.clear();
  });

  it("stores a value", () => {
    cache.set("a", 1);
    expect(cache.size).toBe(1);
  });
}

describe("clears before", clearsBefore);

function clearsAfter() {
  afterEach(() => {
    names.clear();
  });

  it("adds a name", () => {
    names.add("a");
    expect(names.size).toBe(1);
  });
}

describe("clears after", clearsAfter);

const emptiesRows = () => {
  beforeEach(() => {
    rows.length = 0;
  });

  it("adds a row", () => {
    rows.push(1);
    expect(rows).toEqual([1]);
  });
};

describe("empties rows", emptiesRows);

function keepsValues() {
  it("adds to the kept values", () => {
    kept.push(1); // report
    expect(kept).toContain(1);
  });
}

describe("keeps values", keepsValues);

function clearsOnce() {
  beforeAll(() => {
    once.clear();
  });

  it("stores after one cleanup", () => {
    once.set("a", 1); // report
    expect(once.size).toBe(1);
  });
}

describe("clears once", clearsOnce);

function holdsInlineSuite() {
  describe("inline", () => {
    beforeEach(() => {
      inner.clear();
    });

    it("stores inside the inline suite", () => {
      inner.set("a", 1);
      expect(inner.size).toBe(1);
    });
  });

  it("stores beside the inline suite", () => {
    inner.set("b", 1); // report
    expect(inner.has("b")).toBe(true);
  });
}

describe("holds an inline suite", holdsInlineSuite);

function storesInside() {
  it("stores below the outer hook", () => {
    outer.set("a", 1);
    expect(outer.size).toBe(1);
  });
}

function holdsNamedSuite() {
  beforeEach(() => {
    outer.clear();
  });

  describe("named inside", storesInside);
}

describe("holds a named suite", holdsNamedSuite);

function storesByName() {
  byName.set("a", 1);
  expect(byName.size).toBe(1);
}

function clearByName() {
  byName.clear();
}

function namesEverything() {
  describe("named callbacks", () => {
    beforeEach(clearByName);
    it("stores through a named test", storesByName);
  });
}

describe("names everything", namesEverything);

function addsFirst() {
  beforeEach(() => {
    list = [];
    count = 0;
    unevenCount = 0;
  });

  it("adds in the first suite", () => {
    list.push(1);
    count += 1;
    unevenCount += 1; // report
    expect(list).toHaveLength(count);
  });
}

function addsSecond() {
  beforeEach(() => {
    list = [];
    count = 0;
  });

  it("adds in the second suite", () => {
    list.push(2);
    count += 1;
    unevenCount += 1; // report
    expect(list).toHaveLength(count);
  });
}

describe("adds first", addsFirst);
describe("adds second", addsSecond);

function clearsBesideOthers() {
  beforeEach(() => {
    together.clear();
    concurrentCount = 0;
  });

  it("adds beside the other tests", () => {
    concurrentCount += 1; // report
    expect(concurrentCount).toBe(1);
  });

  it.sequential("adds alone", () => {
    together.set("a", 1);
    expect(together.size).toBe(1);
  });
}

describe.concurrent("clears beside others", clearsBesideOthers);

function storesMixed() {
  it("stores with and without a hook around it", () => {
    mixed.set("a", 1); // report
    expect(mixed.has("a")).toBe(true);
  });
}

describe("has a hook around it", () => {
  beforeEach(() => {
    mixed.clear();
  });

  describe("cleared", storesMixed);
});

describe("has no hook around it", storesMixed);
