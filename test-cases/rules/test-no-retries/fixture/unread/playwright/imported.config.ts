import { defineConfig } from "@playwright/test";
import { baseOptions } from "../src/options";

export default defineConfig(baseOptions, { workers: 4 });
