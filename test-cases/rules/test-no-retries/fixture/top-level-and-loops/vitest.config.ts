import { defineConfig } from "vitest/config";
import { isCI } from "./env";

export default defineConfig({
  test: {
    retry: isCI ? 2 : 0,
  },
});
