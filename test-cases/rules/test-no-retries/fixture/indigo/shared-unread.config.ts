import { defineConfig } from "@playwright/test";
import { shared } from "./shared";

export default defineConfig({ projects: [...shared] }, readOptions(), { retries: 0 });
