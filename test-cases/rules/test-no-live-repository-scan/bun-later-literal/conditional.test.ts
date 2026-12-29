import { mock, test } from "bun:test";
import { browse } from "./bins";
mock.module("./bins", () => ({ browse: mock(() => []) }));
if (process.env.REPLACE) mock.module("./bins", () => ({ browse: () => ["silt"] }));
test("optional replacement", () => browse());
