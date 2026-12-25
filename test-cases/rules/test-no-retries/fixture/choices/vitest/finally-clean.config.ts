import { defineConfig } from "vitest/config";

export default defineConfig(() => {
  try {
    return { test: { retry: 2 } };
  } finally {
    return { test: { retry: 0 } };
  }
});
