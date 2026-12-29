import { mock, test } from "bun:test";
import { read } from "./relay";
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("only here", () => {
  mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
  read();
});
test("sibling", () => read());
