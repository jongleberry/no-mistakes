import { defineConfig } from "vitest/config";
import { testOptions } from "../src/make";

const test = { retry: 0 };
Object.assign(test, testOptions);

export default defineConfig({ test });
