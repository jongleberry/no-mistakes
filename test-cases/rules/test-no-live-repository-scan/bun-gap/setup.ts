import { mock } from "bun:test";
mock.module("./logger", () => ({ log: mock(() => {}) }));
