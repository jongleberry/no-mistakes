import { defineConfig } from "vitest/config";
import { sharedProjects } from "@example/vitest-projects";

export default defineConfig({ test: { projects: [...sharedProjects] } });
