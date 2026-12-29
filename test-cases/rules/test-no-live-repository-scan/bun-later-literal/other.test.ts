import { mock, test } from "bun:test";
import { browse } from "./bins";
mock.module("./bins", () => ({ browse: mock(() => []) }));
mock.module("./bins", () => ({ measure: () => 5 }));
test("other export", () => browse());
