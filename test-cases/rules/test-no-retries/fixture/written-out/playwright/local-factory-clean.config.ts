import { defineConfig } from "@playwright/test";

function createConfig() {
  return { retries: 0 };
}

export default defineConfig(createConfig());
