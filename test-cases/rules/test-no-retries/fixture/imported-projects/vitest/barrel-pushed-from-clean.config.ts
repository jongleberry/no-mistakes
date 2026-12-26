import { defineConfig } from "vitest/config";
import { unmodifiedProjects } from "../src/barrel-pushed-from-clean";

export default defineConfig({ test: { projects: [...unmodifiedProjects] } });
