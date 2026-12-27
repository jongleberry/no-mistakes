import { defineConfig } from "vitest/config";
const shared = { name: "x" };
const one = { test: shared };
shared.retry = 2;
export default defineConfig({ test: { ...one.test } });
