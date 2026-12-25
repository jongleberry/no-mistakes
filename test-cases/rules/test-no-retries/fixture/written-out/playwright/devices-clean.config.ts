import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  projects: [{ name: "phone", ...devices["Pixel 7"] }],
});
