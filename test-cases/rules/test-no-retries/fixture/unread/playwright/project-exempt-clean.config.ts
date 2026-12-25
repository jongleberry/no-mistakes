import { defineConfig } from "@playwright/test";
import { baseOptions } from "../src/options";

export default defineConfig({
  projects: [{ name: "desktop" }, { ...baseOptions, name: "remote-grid" }],
});
