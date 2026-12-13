import { defineConfig } from "@playwright/test";

export default defineConfig({
  projects: [{ ...{ [`timeout`]: 5000 }, get [`timeout`]() { return 1000; } }],
});
