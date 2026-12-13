import { defineConfig } from "@playwright/test";

function makeBase() {
  const defineConfig = (options) => ({ ...options, projects: [{ testDir: "desktop" }] });
  const base = defineConfig({ projects: [{ testDir: "browser" }] });
  return { ...base };
}
export default defineConfig({ ...makeBase() });
