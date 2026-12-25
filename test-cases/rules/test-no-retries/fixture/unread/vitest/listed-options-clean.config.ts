import { defineConfig } from "vitest/config";
import options from "./options.config";

export default defineConfig({ test: { ...options, retry: 0 } });
