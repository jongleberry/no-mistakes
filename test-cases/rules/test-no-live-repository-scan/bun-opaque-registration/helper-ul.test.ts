import { mock, test } from "bun:test";
import { read } from "./relay";
mock.module("./indexer", () => ({ entries: mock(() => []) }));
read();
mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
test("registered", () => {});
