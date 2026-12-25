import { defineConfig } from "vitest/config";
import { makeProjects } from "project-kit";

export default defineConfig({ test: { projects: makeProjects() } });
