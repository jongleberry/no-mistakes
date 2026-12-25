import { defineConfig } from "vitest/config";

let test = { retry: 0 };
if (process.env.CI) test = { retry: 2 };

// Which value applies is not read, so the block is unanalyzable.
export default defineConfig({ test });
