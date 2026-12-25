import { beforeEach, describe, expect, it } from "vitest";

const shared: number[] = [1];
let list: number[] = [];
let wrapped = 0;
let expression = 0;
let suite = 0;
let stored = 0;
let plain = 0;

beforeEach(() => {
  list = [];
});

function fillsThenKeeps() {
  list.push(1); // report
  list = shared;
}

it("fills the fresh array", fillsThenKeeps);

it("fills the shared array through a cast", () => {
  (fillsThenKeeps as () => void)();
  (fillsThenKeeps as () => void)();
  expect(list).toBe(shared);
});

function fillsForwarded() {
  list.push(2); // report
  list = shared;
}

it("fills the fresh array", fillsForwarded);

it("fills the shared array through call", () => {
  fillsForwarded.call(null);
  fillsForwarded.call(null);
  expect(list).toBe(shared);
});

function fillsOnlyAsTest() {
  list.push(3);
  list = shared;
}

it("fills the fresh array through a cast", fillsOnlyAsTest as () => void);

function addsWrapped() {
  wrapped += 1; // report
  expect(wrapped).toBeGreaterThan(0);
}

describe("resets the wrapped count", () => {
  beforeEach(() => {
    wrapped = 0;
  });

  it("adds", addsWrapped);
});

it("adds through a cast without the hook", () => {
  (addsWrapped as () => void)();
});

const addsExpression = function adds() {
  expression += 1; // report
  expect(expression).toBeGreaterThan(0);
};

describe("resets the count of the expression", () => {
  beforeEach(() => {
    expression = 0;
  });

  it("adds", addsExpression);
});

it("adds through the outer name without the hook", () => {
  addsExpression();
});

function suiteCases() {
  it("adds in a suite that is also forwarded", () => {
    suite += 1; // report
    expect(suite).toBeGreaterThan(0);
  });
}

describe("resets the count of the suite", () => {
  beforeEach(() => {
    suite = 0;
  });

  describe("cases", suiteCases);
});

describe("forwards the suite without the hook", () => {
  suiteCases.call(null);
});

function addsStored() {
  stored += 1; // report
  expect(stored).toBeGreaterThan(0);
}

const steps = [addsStored];

describe("resets the stored count", () => {
  beforeEach(() => {
    stored = 0;
  });

  it("adds", addsStored);
});

it("adds from a list without the hook", () => {
  for (const step of steps) step();
});

const addsPlain = function adds() {
  plain += 1;
  expect(plain).toBe(1);
};

describe("resets the plain count", () => {
  beforeEach(() => {
    plain = 0;
  });

  it("adds", addsPlain);
  it("adds through a call", () => {
    addsPlain();
  });
});

it("creates the object after the write", () => {
  class Later {
    size = list.push(4); // report
  }
  list = shared;
  expect(new Later().size).toBeGreaterThan(1);
});

it("creates the object before the write", () => {
  const size = { value: list.push(4) };
  list = shared;
  expect(size.value).toBe(1);
});

it("keeps the shared array in the test of a later case", () => {
  switch (list.length) {
    default:
      list.push(5); // report
      break;
    case (list = shared).length:
      break;
  }
  expect(list).toBe(shared);
});

it("keeps the shared array in a later case", () => {
  switch (list.length) {
    case 0:
      list.push(5);
      break;
    default:
      list = shared;
  }
  expect(list).toHaveLength(1);
});
