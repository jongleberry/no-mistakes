import { defineConfig } from "@playwright/test";

const ci = Boolean(process.env.CI);
const parallel = ci ? true : false;
const parallelChain = ci ? parallel : false;

export default defineConfig(
  ci ? { fullyParallel: parallelChain } : { fullyParallel: true },
);
