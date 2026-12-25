import { defineConfig } from "vitest/config";

const test = { retry: 0, globals: true };

// Quiet: the object is read and copied here, never changed.
console.log(test.retry, Object.assign({}, test), Object.keys(test).push("done"));

export default defineConfig({ test });
