import { defineConfig } from "@playwright/test";

export default defineConfig({
  projects: [
    { name: "legacy", retries: 2, fullyParallel: false },
    { name: "fixed", retries: 0, fullyParallel: true },
  ],
});
