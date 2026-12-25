import { defineConfig } from "@playwright/test";
import { devices } from "../src/options";

export default defineConfig({ retries: 0, projects: [{ name: "desktop" }, ...devices] });
