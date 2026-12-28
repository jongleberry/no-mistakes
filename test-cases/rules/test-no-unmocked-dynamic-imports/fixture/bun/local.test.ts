import { test, mock } from "bun:test";
test("local", async () => { mock.module("local", () => ({})); await import("local"); });
test("other", () => import("local"));
