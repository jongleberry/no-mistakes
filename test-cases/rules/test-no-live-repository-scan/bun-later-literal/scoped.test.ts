import { mock, test } from "bun:test";
import { browse } from "./bins";
mock.module("./bins", () => ({ browse: mock(() => []) }));
test("narrower scope", () => {
  mock.module("./bins", () => ({ browse: () => ["silt"] }));
  browse();
});
