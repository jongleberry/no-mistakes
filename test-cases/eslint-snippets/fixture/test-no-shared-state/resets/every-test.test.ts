import { afterEach, beforeEach, describe, expect, it } from "vitest";

const describeDb = process.env.DB ? describe : describe.skip;

let inner = 0;
let innerAfter = 0;
let wrapped = 0;
let wrappedInline = 0;
let helped = 0;
let conditional = 0;
let conditionalSuite = 0;
let role = "user";
let kept = 0;
let named = 0;
let cleaned = 0;

const resetWrapped = () => {
  wrapped = 0;
};
const resetHelped = () => {
  helped = 0;
};
const resetNamed = () => {
  named = 0;
};

function useHelped() {
  beforeEach(resetHelped);
}

describe("a suite that does not hold every use", () => {
  beforeEach(() => {
    inner = 0;
  });
  afterEach(() => {
    innerAfter = 0;
  });

  it("adds", () => {
    inner += 1; // report
    innerAfter += 1; // report
    expect(inner).toBe(1);
  });
});

it("reads without the hook", () => {
  expect(inner + innerAfter).toBe(0);
});

describeDb("with a database", () => {
  beforeEach(resetWrapped);
  beforeEach(() => {
    wrappedInline = 0;
  });

  it("reads", () => {
    expect(wrapped + wrappedInline).toBe(0);
  });
});

describe("a suite that calls a helper", () => {
  useHelped();

  it("reads", () => {
    expect(helped).toBe(0);
  });
});

it("runs without the wrapped hooks", () => {
  wrapped += 1; // report
  wrappedInline += 1; // report
  helped += 1; // report
  expect(wrapped).toBe(1);
});

if (process.env.CI) {
  beforeEach(() => {
    conditional = 0;
  });
}

it("runs with a hook that may be missing", () => {
  conditional += 1; // report
  expect(conditional).toBe(1);
});

describe("a suite with an early return", () => {
  if (!process.env.CI) return;
  beforeEach(() => {
    conditionalSuite = 0;
  });

  it("adds", () => {
    conditionalSuite += 1; // report
    expect(conditionalSuite).toBe(1);
  });
});

beforeEach(() => {
  role = "user";
});

describe("admin", () => {
  role = "admin"; // report

  it("is an admin", () => {
    expect(role).toBe("admin");
  });
});

it("changes the role", () => {
  role = "guest";
  expect(role).toBe("guest");
});

describe("a suite that holds every use", () => {
  beforeEach(() => {
    kept = 0;
  });
  beforeEach(resetNamed);
  afterEach(() => {
    cleaned = 0;
  });

  it("adds", () => {
    kept += 1;
    named += 1;
    cleaned += 1;
    expect(kept).toBe(1);
  });

  describe("a suite inside it", () => {
    it("adds too", () => {
      kept += 1;
      expect(kept).toBe(1);
    });
  });
});
