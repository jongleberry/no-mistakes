import { defineConfig } from "vitest/config";
import { assignedCleanProjects } from "../src/assigned-projects-clean";

export default defineConfig({ test: { projects: [...assignedCleanProjects] } });
