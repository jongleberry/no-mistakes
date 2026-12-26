import { defineConfig } from "vitest/config";
import { projectProjects } from "../src/by-project";

export default defineConfig({ test: { projects: [...projectProjects] } });
