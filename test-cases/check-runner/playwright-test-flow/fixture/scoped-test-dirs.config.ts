import { defineConfig } from "@playwright/test";

export default defineConfig({
  projects: [
    { name: "present", testDir: "./scoped/present" },
    { name: "in-scope", testDir: "./scoped/missing" },
    { name: "partial-prefix", testDir: "./scoped/present-missing" },
    { name: "excluded", testDir: "./scoped/excluded" },
    { name: "outside-include", testDir: "./other-missing" },
  ],
});
