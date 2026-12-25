import { defineConfig } from "vitest/config";

function nested(depth: number): object {
  return depth > 0 ? nested(depth - 1) : { test: { retry: 0 } };
}

export default defineConfig(nested(2));
