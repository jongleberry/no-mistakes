import { defineConfig } from "vitest/config";
import { assignedProjects } from "../src/assigned-projects";

export default defineConfig({ test: { projects: [...assignedProjects] } });
