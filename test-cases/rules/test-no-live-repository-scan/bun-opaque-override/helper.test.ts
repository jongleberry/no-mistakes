import { mock, test } from "bun:test";
import { read } from "./relay";
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("after opaque override", () => read());
