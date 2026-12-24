import { beforeEach, expect, it } from "vitest";
import { groups } from "./groups";

let list: number[];
let names: Map<string, number>;

beforeEach(() => {
  list = [];
  names = new Map();
});

it("adds to the last group", () => {
  groups.forEach((group) => {
    list = group.ids;
  });
  list.push(1); // report
  expect(list).toContain(1);
});

it("adds to a copy of the last group", () => {
  groups.forEach(() => {
    list = [1, 2];
  });
  list.push(3);
  expect(list).toHaveLength(3);
});

it("adds to the names of the last group", () => {
  groups.forEach((group) => {
    names = group.names;
  });
  names.set("Ada", 1); // report
  expect(names.size).toBe(1);
});

it("adds to the values of the hook", () => {
  names.set("Ada", 1);
  list.push(1);
  expect(list).toHaveLength(1);
});
