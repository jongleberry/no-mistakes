import { defineConfig } from "@playwright/test";

// Playwright does not call an exported function.
export default function config() {
  return defineConfig({ retries: 2 });
}
