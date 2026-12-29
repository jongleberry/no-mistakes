import { mock, test } from "bun:test";
import { entries } from "./indexer";
test("only here", () => {
  mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
});
test("sibling", () => {});
