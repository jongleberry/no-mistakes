import { defineConfig } from "vitest/config";

let test = { retry: 0 };
if (process.env.CI) test = { retry: 2 };

export default defineConfig({ test });
