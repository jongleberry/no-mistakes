import { defineConfig } from "@playwright/test";
import { mixedCleanBrowsers } from "../src/playwright-mixed-clean";

export default defineConfig({ retries: 0, projects: [...mixedCleanBrowsers] });
