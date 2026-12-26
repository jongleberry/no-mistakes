import { defineConfig } from "vitest/config";
import { builtProjects } from "../src/call-projects";

export default defineConfig({ test: { projects: [...builtProjects] } });
