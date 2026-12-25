import { readFileSync } from "node:fs";
import { defineConfig } from "vitest/config";

export default defineConfig(() => {
  try {
    return { test: { name: readFileSync("name.txt", "utf8"), retry: 0 } };
  } catch {
    return { test: { retry: 3 } };
  }
});
