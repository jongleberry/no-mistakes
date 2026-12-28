import { defineConfig } from "vitest/config";
const budget = { testTimeout: 5_000 };
const iso = { isolate: true, ...budget };
export default defineConfig({ test: { projects: [{ test: { name: "a", ...iso } }] } });
