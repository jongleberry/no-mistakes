import { defineConfig } from "@playwright/test";

const { env } = process;

// Only CI lists the project twice, and there the later one clears the count.
export default defineConfig(
  { projects: env.CI ? [{ name: "desktop", retries: 2 }] : [] },
  { projects: [...(env.CI ? [{ name: "desktop", retries: 0 }] : [])] },
);
