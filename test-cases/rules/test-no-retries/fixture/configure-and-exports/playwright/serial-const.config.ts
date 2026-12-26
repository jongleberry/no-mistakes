import { defineConfig } from "@playwright/test";

const workers = 1;
const parallel = false;
const ciWorkers = 1;

export default defineConfig({
  workers,
  fullyParallel: parallel,
  projects: [
    { name: "checkout", workers: process.env.CI ? ciWorkers : 4 },
    { name: "billing", fullyParallel: parallel },
  ],
});
