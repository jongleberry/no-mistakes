import { defineConfig } from "vitest/config";
import { mixedProjects } from "../src/mixed-projects";

export default defineConfig({ test: { projects: [...mixedProjects] } });
