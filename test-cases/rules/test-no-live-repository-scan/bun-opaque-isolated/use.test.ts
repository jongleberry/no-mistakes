import { mock, test } from "bun:test";
import { entries } from "./indexer";
import { read } from "./relay";
test("only here", () => {
  mock.module("./indexer", () => ({
    entries: () => [],
    viaRelay: () => [],
    atSetup: () => [],
  }));
});
test("no local mock", () => {
  entries();
  read();
});
