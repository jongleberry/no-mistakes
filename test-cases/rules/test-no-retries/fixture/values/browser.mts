const maybe = process.env.CI ? (isSlow() ? 2 : 0) : 0;
const settings = { retry: maybe };
import { defineConfig } from "@playwright/test";
export default defineConfig({
  projects: [
    { name: "ci", retries: process.env.CI ? 2 : undefined },
    { name: "object", retries: { count: 2 } },
    { name: "mixed", retries: process.env.CI ? process.env.RETRY : 2 },
    { name: "case0", retries: process.env.CI ? (isSlow() ? 2 : 0) : 0 },
    { name: "case1", retries: process.env.CI ? 2 : 0 },
    { name: "case2", retries: false && 2 },
    { name: "case3", retries: Number({ count: 0, valueOf: () => 2 }) },
    { name: "case4", retries: process.env.CI ? (process.env.CI ? 0 : 2) : 0 },
    { name: "case5", retries: process.env.CI === true ? 2 : 0 },
    { name: "case6", retries: process.env.CI ? (process.env.OTHER ? 2 : 0) : 0 },
    { name: "case7", retries: { count: 2 } },
    { name: "case8", retries: +{ count: 0, valueOf: () => 2 } },
    { name: "case9", retries: maybe },
    { name: "case10", retries: settings.retry },
    { name: "case11", retries: { ...settings, count: 2 } },
    { name: "case12", retries: process.env.CI && (isSlow() ? 2 : 0) },
  ],
});
