import { defineConfig } from "@playwright/test";

function createConfig() {
  return { retries: 2 };
}

export default defineConfig(createConfig());
