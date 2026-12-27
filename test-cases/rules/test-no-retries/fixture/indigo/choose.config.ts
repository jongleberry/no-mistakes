import { defineConfig } from "@playwright/test";
import { choose } from "./guards";

export default choose(defineConfig({ retries: 0 }));
