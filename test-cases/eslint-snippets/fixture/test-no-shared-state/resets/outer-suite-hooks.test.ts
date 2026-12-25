import { beforeEach, describe, expect, it } from "vitest";

let count = 0;
let nested = 0;
let twice = 0;
let once = 0;
let called = 0;
let byName = 0;
let state = { total: 0 };
let user: string | undefined;

function countCases() {
  it("adds one", () => {
    count += 1;
    expect(count).toBe(1);
  });
}

describe("counter", () => {
  beforeEach(() => {
    count = 0;
  });

  describe("cases", countCases);
});

function nestedCases() {
  it("adds one below a named suite", () => {
    nested += 1;
    expect(nested).toBe(1);
  });
}

function nestedCounter() {
  beforeEach(() => {
    nested = 0;
  });

  describe("cases", nestedCases);
}

describe("nested counter", nestedCounter);

function twiceCases() {
  it("adds one in both suites", () => {
    twice += 1;
    expect(twice).toBe(1);
  });
}

describe("first counter", () => {
  beforeEach(() => {
    twice = 0;
  });

  describe("cases", twiceCases);
});

describe("second counter", () => {
  beforeEach(() => {
    twice = 0;
  });

  describe("cases", twiceCases);
});

function onceCases() {
  it("adds one with and without the hook", () => {
    once += 1; // report
    expect(once).toBeGreaterThan(0);
  });
}

describe("counter with the hook", () => {
  beforeEach(() => {
    once = 0;
  });

  describe("cases", onceCases);
});

describe("counter without the hook", () => {
  describe("cases", onceCases);
});

function calledCases() {
  it("adds one in a suite that is also called", () => {
    called += 1; // report
    expect(called).toBeGreaterThan(0);
  });
}

describe("counter of a called suite", () => {
  beforeEach(() => {
    called = 0;
  });

  describe("cases", calledCases);
});

describe("calls the suite", () => {
  calledCases();
});

function addsByName() {
  byName += 1;
  expect(byName).toBe(1);
}

describe("counter of a named test", () => {
  beforeEach(() => {
    byName = 0;
  });

  it("adds one by name", addsByName);
});

function totalCases() {
  it("adds to the total", () => {
    state.total += 1;
    expect(state.total).toBe(1);
  });
}

describe("total", () => {
  beforeEach(() => {
    state = { total: 0 };
  });

  describe("cases", totalCases);
});

function userCases() {
  it("signs in", () => {
    user = "Ada";
    expect(user).toBe("Ada");
  });
}

describe("user", () => {
  beforeEach(() => {
    user = undefined;
  });

  describe("cases", userCases);
});

function repeatedCases() {
  describe("again", repeatedCases);
  it("adds one in a suite that registers itself", () => {
    repeated += 1;
    expect(repeated).toBe(1);
  });
}

let repeated = 0;

describe("repeated", () => {
  beforeEach(() => {
    repeated = 0;
  });

  describe("cases", repeatedCases);
});

let read = 0;

function readCases() {
  it("reads the count in a callback", () => {
    read += 1;
    expect(["a"].map(() => read)).toEqual([1]);
  });
}

describe("read", () => {
  beforeEach(() => {
    read = 0;
  });

  describe("cases", readCases);
});
