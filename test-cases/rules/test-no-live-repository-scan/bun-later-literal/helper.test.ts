import { mock, test } from "bun:test";
import { inspectBins } from "./reader";
mock.module("./bins", () => ({ browse: mock(() => []) }));
mock.module("./bins", () => ({ browse: () => ["silt"] }));
test("last registration", () => inspectBins());
