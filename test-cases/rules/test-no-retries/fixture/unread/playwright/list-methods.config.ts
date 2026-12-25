import { defineConfig } from "@playwright/test";

const browsers = ["chromium", "firefox"];
const desktop = [{ name: "desktop" }];

export default defineConfig({
  projects: [
    ...browsers.map((name) => ({ name, retries: 2 })),
    ...desktop.concat({ name: "phone" }),
  ],
});
