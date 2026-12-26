import { defineConfig } from "vitest/config";
import { makeProjects } from "../src/call-projects";

export default defineConfig({ test: { projects: [...makeProjects()] } });
