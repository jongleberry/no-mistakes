import { defineConfig } from "@playwright/test";
import { inspect } from "./inspect";

export default inspect(defineConfig({ retries: 0 }));
