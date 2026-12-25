import { defineConfig } from "@playwright/test";
import { devices } from "../src/options";

// `retries: 0` does not replace a count that the entry sets for itself.
export default defineConfig({ projects: [{ name: "desktop" }, devices[0]], retries: 0 });
