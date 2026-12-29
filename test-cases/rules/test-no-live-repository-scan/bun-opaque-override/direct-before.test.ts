import { mock, test } from "bun:test";
import { entries } from "./indexer";
entries();
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("registered", () => {});
