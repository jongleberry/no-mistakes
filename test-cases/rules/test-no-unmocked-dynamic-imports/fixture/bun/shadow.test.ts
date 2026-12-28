import { test, mock } from "bun:test";
test("shadow", async (mock) => { mock.module("fake", () => ({})); await import("fake"); });
