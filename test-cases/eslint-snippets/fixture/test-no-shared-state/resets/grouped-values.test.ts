import { beforeEach, expect, it } from "vitest";
import { groups } from "./groups";

let list: number[];

beforeEach(() => {
  list = [];
});

it("adds to the last group", () => {
  groups.forEach((group) => {
    list = group;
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

it("adds to the list of the hook", () => {
  list.push(1);
  expect(list).toHaveLength(1);
});
