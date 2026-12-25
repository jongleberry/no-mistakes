import { defineConfig } from "vitest/config";
import { shared } from "../src/make";

export default defineConfig(({ mode }) => ({ ...shared, test: { retry: 0 } }));
