import { defineConfig } from "vitest/config";
import { projects } from "./module.mts";
export default defineConfig({ test: { projects } });
