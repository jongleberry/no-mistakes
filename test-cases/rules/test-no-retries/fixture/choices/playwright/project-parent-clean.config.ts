import { defineConfig } from "@playwright/test";

const { env } = process;

export default defineConfig(
  env.CI
    ? { projects: [env.CI ? { name: "desktop", retries: 0 } : { name: "desktop", retries: 2 }] }
    : {},
);
