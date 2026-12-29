import { mock, test } from "bun:test";
import { entries } from "./indexer";
mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("opaque again", () => entries());
