import { mock, test } from "bun:test";
import { browse } from "./bins";
mock.module("./bins", () => ({ browse: mock(() => []) }));
mock.module("./bins", () => ({ browse: () => ["silt"] }));
test("last registration", () => browse());
