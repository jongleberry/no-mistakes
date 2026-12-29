import { mock, test } from "bun:test";
import { read } from "./relay";
read();
mock.module("./indexer", () => ({ entries: mock(() => []) }));
test("registered", () => {});
