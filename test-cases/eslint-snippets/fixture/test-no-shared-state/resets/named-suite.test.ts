import { beforeEach, describe, expect, it } from "vitest";

let count = 0;

beforeEach(() => {
  count = 0;
});

function addsTogether() {
  it("adds with the other tests", () => {
    count++; // report
    expect(count).toBe(1);
  });
}

describe.concurrent("together", addsTogether);

function addsAlone() {
  it("adds after its own reset", () => {
    count++;
    expect(count).toBe(1);
  });
}

describe("apart", addsAlone);

describe.concurrent("later", addsLater);

function addsLater() {
  it("adds in a suite registered above", () => {
    count++; // report
    expect(count).toBe(1);
  });
}

function addsInSequence() {
  it.sequential("adds alone inside a concurrent suite", () => {
    count++;
    expect(count).toBe(1);
  });
}

describe.concurrent("mixed", addsInSequence);

function addsInside() {
  it("adds inside the named inner suite", () => {
    count++; // report
    expect(count).toBe(1);
  });
}

function registersInner() {
  describe("inner", addsInside);
}

describe.concurrent("outer", registersInner);

function addsInsideAlone() {
  it("adds inside a sequential inner suite", () => {
    count++;
    expect(count).toBe(1);
  });
}

function registersInnerAlone() {
  describe("inner apart", addsInsideAlone);
}

describe("outer apart", registersInnerAlone);

function addsByName() {
  count++; // report
  expect(count).toBe(1);
}

function namesTheTest() {
  it("adds through a named test", addsByName);
}

describe.concurrent("by name", namesTheTest);

function addsByNameAlone() {
  count++;
  expect(count).toBe(1);
}

function namesTheQuietTest() {
  it("adds through a named test in sequence", addsByNameAlone);
}

describe("by name apart", namesTheQuietTest);

function addsAgain() {
  describe("again", addsAgain);
  it("adds in a suite that registers itself", () => {
    count++; // report
    expect(count).toBe(1);
  });
}

describe.concurrent("recursive", addsAgain);

function addsInInheritedSuite() {
  it("adds in a named suite inside a concurrent one", () => {
    count++; // report
    expect(count).toBe(1);
  });
}

describe.concurrent("inherits", () => {
  describe("named inside", addsInInheritedSuite);
});

function addsInInheritedQuiet() {
  it("adds in a named suite inside a sequential one", () => {
    count++;
    expect(count).toBe(1);
  });
}

describe("inherits apart", () => {
  describe("named inside apart", addsInInheritedQuiet);
});
