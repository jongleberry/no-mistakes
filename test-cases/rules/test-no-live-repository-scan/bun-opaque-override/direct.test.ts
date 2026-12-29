import { mock, test } from "bun:test";
import { entries } from "./indexer";
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("after opaque override", () => entries());
