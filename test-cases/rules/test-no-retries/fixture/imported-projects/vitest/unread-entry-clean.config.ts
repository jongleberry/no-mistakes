import { defineConfig } from "vitest/config";
import { mixedCleanProjects } from "../src/mixed-projects-clean";

export default defineConfig({ test: { projects: [...mixedCleanProjects] } });
