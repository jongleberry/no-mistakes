import { mock, test } from "bun:test";
import { browse } from "./bins";
mock.module("./bins", () => ({ browse: mock(() => []) }));
mock.module("./bins", () => ({ browse: () => ["clay"] }));
mock.module("./bins", () => ({ browse: mock(() => []) }));
test("later unreadable override", () => browse());
