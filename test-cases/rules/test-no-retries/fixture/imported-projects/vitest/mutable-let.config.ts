import { defineConfig } from "vitest/config";
import { mutableProjects } from "../src/mutable-projects";

export default defineConfig({ test: { projects: [...mutableProjects] } });
