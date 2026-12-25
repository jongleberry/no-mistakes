import { defineConfig } from "vitest/config";

const shared = { retry: 0 };
const test = shared;

export default defineConfig({ test });
