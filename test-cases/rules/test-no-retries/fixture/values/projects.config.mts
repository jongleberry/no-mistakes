import { defineConfig } from "vitest/config";
import { projects } from "./projects.mts";
export default defineConfig({ test: { projects } });
