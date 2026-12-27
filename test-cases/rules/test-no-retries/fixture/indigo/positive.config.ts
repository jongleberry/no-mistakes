import { defineConfig } from "@playwright/test";
import { echo } from "./guards";

export default echo(defineConfig({ retries: 2 }));
