import { defineConfig } from "@playwright/test";

const ci = false;
const parallel = ci ? false : true;

export default defineConfig({ fullyParallel: parallel });
