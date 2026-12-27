import { defineConfig } from "@playwright/test";
import { amend } from "./guards";

export default amend(defineConfig({ retries: 0 }));
