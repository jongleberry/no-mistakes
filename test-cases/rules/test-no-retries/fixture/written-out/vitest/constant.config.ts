import { defineConfig } from "vitest/config";

const retry = 2;
const test = { retry };

export default defineConfig({ test });
