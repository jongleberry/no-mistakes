import { defineConfig } from "vitest/config";
import catalogProjects from "../src/default-projects";

export default defineConfig({ test: { projects: [...catalogProjects] } });
