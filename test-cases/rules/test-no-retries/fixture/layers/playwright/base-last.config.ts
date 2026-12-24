import { defineConfig } from "@playwright/test";
import { shared } from "../src/base";

export default defineConfig({ retries: 2 }, shared);
