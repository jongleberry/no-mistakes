import { defineConfig } from "vitest/config";

const shared = { retry: 2 };
const test = shared;

export default defineConfig({ test });
