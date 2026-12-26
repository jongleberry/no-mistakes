import { defineConfig } from "@playwright/test";
import { mixedBrowsers } from "../src/playwright-mixed";

export default defineConfig({ retries: 0, projects: [...mixedBrowsers] });
