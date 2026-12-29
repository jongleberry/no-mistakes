import { mock, test } from "bun:test";
import { entries } from "./indexer";
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("only here", () => {
  mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
  entries();
});
test("sibling", () => entries());
