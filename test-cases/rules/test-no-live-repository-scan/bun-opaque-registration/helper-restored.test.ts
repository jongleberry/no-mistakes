import { mock, test } from "bun:test";
import { read } from "./relay";
mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("opaque again", () => read());
