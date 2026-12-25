import { defineConfig } from "vitest/config";
import { reporters } from "../src/make";

const { env } = process;

export default defineConfig({
  test: { retry: 0, ...(env.CI ? { reporters } : {}), ...(env.DEBUG && { silent: false }) },
});
