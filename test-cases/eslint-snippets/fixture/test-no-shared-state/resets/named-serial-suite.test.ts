import { expect, test } from "@playwright/test";

const inOrder = new Map<string, number>();
const inAnyOrder = new Map<string, number>();

function runsInOrder() {
  test.beforeAll(() => {
    inOrder.clear();
  });

  test("stores for the next step", () => {
    inOrder.set("a", 1);
    expect(inOrder.size).toBe(1);
  });
}

function holdsSerialSuite() {
  test.describe.serial("in order", runsInOrder);
}

test.describe("holds a serial suite", holdsSerialSuite);

function runsInAnyOrder() {
  test.beforeAll(() => {
    inAnyOrder.clear();
  });

  test("stores for no one", () => {
    inAnyOrder.set("a", 1); // report
    expect(inAnyOrder.size).toBe(1);
  });
}

function holdsPlainSuite() {
  test.describe("in any order", runsInAnyOrder);
}

test.describe("holds a plain suite", holdsPlainSuite);
