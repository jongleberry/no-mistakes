import { defineConfig } from "vitest/config";
import { suiteCleanProjects } from "../src/nested-parent-clean";

export default defineConfig({ test: { projects: [...suiteCleanProjects] } });
