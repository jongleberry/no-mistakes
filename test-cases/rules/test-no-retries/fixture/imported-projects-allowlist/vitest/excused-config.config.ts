import { defineConfig } from "vitest/config";
import { configProjects } from "../src/by-config";

export default defineConfig({ test: { projects: [...configProjects] } });
