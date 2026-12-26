import { defineConfig } from "vitest/config";
import { unmodifiedProjects } from "../src/pushed-projects-clean";

export default defineConfig({ test: { projects: [...unmodifiedProjects] } });
