import { defineConfig } from "@playwright/test";
function configure(options: object, mode: string) {
  return mode === "local" ? options : { ...options, projects: [] };
}
export default defineConfig(configure({ projects: [{ testDir: "browser" }] }, "local"), { testDir: "desktop" });
