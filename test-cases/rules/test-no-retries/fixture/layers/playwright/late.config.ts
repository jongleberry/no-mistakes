import { defineConfig } from "@playwright/test";
import { shared } from "../src/base";

const local = { fullyParallel: true };

export default defineConfig(shared, local, {
  retries: 2,
  workers: 1,
});
