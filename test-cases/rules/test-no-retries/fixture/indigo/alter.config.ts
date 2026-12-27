import { defineConfig } from "@playwright/test";
import { alter } from "./guards";

export default alter(defineConfig({ retries: 0 }));
