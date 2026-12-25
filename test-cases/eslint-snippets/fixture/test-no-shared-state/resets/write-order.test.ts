import { beforeEach, expect, it } from "vitest";

const shared: number[] = [1];
const items = [shared];
let list: number[];

beforeEach(() => {
  list = [];
});

it("fills the fresh array before keeping the shared one", () => {
  list.push(1);
  list = shared;
  expect(list).toBe(shared);
});

it("fills the shared array", () => {
  list = shared;
  list.push(1); // report
  expect(list).toContain(1);
});

it("fills only the fresh array", () => {
  for (const item of items) list.push(item[0]);
  expect(list).toHaveLength(items.length);
});

it("keeps the shared array for the next pass", () => {
  for (const item of items) {
    list.push(item[0]); // report
    list = shared;
  }
  expect(list).toBe(shared);
});

it("fills the fresh array before a callback keeps the shared one", () => {
  list.push(1); // report
  items.forEach(() => {
    list = shared;
  });
  expect(list).toBe(shared);
});

it("fills a fresh array from a callback", () => {
  items.forEach(() => {
    list = [];
  });
  list.push(1);
  expect(list).toHaveLength(1);
});

it("fills one branch and keeps the shared array on the other", () => {
  if (items.length === 0) list = shared;
  else list.push(1);
  expect(list).toHaveLength(1);
});

it("fills one side of a conditional expression", () => {
  items.length === 0 ? (list = shared) : list.push(1);
  expect(list).toHaveLength(1);
});

it("fills the tried array", () => {
  try {
    list.push(1);
  } catch {
    list = shared;
  }
  expect(list).toHaveLength(1);
});

it("fills the array after the shared one is kept", () => {
  try {
    list = shared;
  } finally {
    list.push(1); // report
  }
  expect(list).toContain(1);
});

it("fills one case", () => {
  switch (items.length) {
    case 0:
      list = shared;
      break;
    default:
      list.push(1);
      break;
  }
  expect(list).toHaveLength(1);
});

it("keeps the shared array into the next case", () => {
  switch (items.length) {
    case 0:
      list = shared;
    default:
      list.push(1); // report
  }
  expect(list).toContain(1);
});
