import { beforeEach, expect, it } from "vitest";

const shared: number[] = [1];
const groups = [shared];
let list: number[];

beforeEach(() => {
  list = [];
});

it("calls a helper declared above the write", () => {
  const add = () => list.push(1); // report
  list = shared;
  add();
  expect(list).toContain(1);
});

it("calls a helper that fills the fresh array", () => {
  const add = () => list.push(1);
  add();
  expect(list).toHaveLength(1);
});

it("calls a helper function declared above the write", () => {
  function add(value: number) {
    list.push(value); // report
  }
  list = shared;
  add(2);
  expect(list).toContain(2);
});

it("calls a helper in the loop that writes", () => {
  const add = (value: number) => list.push(value); // report
  for (const group of groups) {
    list = group;
    add(3);
  }
  expect(list).toContain(3);
});

it("fills the shared array after a failed try", () => {
  try {
    list = shared;
    throw new Error("failed");
  } catch {
    list.push(1); // report
  }
  expect(list).toContain(1);
});

it("fills the fresh array after a failed try", () => {
  try {
    list = [];
    throw new Error("failed");
  } catch {
    list.push(1);
  }
  expect(list).toHaveLength(1);
});

it("keeps the shared array while it chooses a case", () => {
  switch (groups.length) {
    case (list = shared).length:
      break;
    default:
      list.push(1); // report
  }
  expect(list).toBe(shared);
});

function fillsAndKeeps() {
  list.push(1); // report
  list = shared;
}

it("fills the array once", fillsAndKeeps);

it("fills the array twice", () => {
  fillsAndKeeps();
  fillsAndKeeps();
  expect(list).toBe(shared);
});

function fillsOnceAndKeeps() {
  list.push(1);
  list = shared;
}

it("fills the array only as a test", fillsOnceAndKeeps);
