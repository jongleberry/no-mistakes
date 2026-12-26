import { defineConfig } from "vitest/config";
import { staticProjects } from "../src/call-projects";

export default defineConfig({ test: { projects: [...staticProjects] } });
