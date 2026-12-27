import { defineConfig } from "@playwright/test";
export default defineConfig({
  projects: [
    { name: "ci", retries: process.env.CI ? 2 : undefined },
    { name: "object", retries: { count: 2 } },
    { name: "mixed", retries: process.env.CI ? process.env.RETRY : 2 },
  ],
});
