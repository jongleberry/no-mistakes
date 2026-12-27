import { defineConfig } from "@playwright/test";

const ci = Boolean(process.env.CI);
const parallel = ci ? false : true;
const parallelChain = ci ? parallel : true;

export default defineConfig(
  ci ? { fullyParallel: parallelChain } : { fullyParallel: true },
);
