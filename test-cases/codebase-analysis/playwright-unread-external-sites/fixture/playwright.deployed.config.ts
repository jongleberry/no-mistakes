import { defineConfig } from "@playwright/test";

const deployedUrl = "https://shop.example.com";

export default defineConfig({
  testDir: "./e2e/deployed",
  use: { baseURL: process.env.BASE_URL ?? deployedUrl },
});
