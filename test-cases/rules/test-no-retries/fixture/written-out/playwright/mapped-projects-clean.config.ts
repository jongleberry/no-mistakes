import { defineConfig } from "@playwright/test";

const browsers = ["chromium", "firefox"];

export default defineConfig({
  retries: 0,
  projects: browsers.map((browser) => ({
    name: browser,
    retries: 0,
    use: { browserName: browser },
  })),
});
