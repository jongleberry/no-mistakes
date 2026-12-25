import { defineConfig } from "@playwright/test";
import { make } from "../config/retries";

// Quiet here: the rule reports the count in config/retries.ts.
export default defineConfig(make(5));
