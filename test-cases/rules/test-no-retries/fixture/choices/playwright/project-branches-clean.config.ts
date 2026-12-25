import { defineConfig } from "@playwright/test";

const { env } = process;

export default defineConfig(
  { projects: [env.CI ? { name: "desktop", retries: 2 } : { name: "phone", retries: 0 }] },
  { projects: [env.CI ? { name: "desktop", retries: 0 } : { name: "phone" }] },
);
