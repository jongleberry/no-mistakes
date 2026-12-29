import { mock } from "bun:test";
mock.module("./bins", () => ({ browse: () => ["silt"] }));
