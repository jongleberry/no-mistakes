import { defineConfig } from "vitest/config";
import catalogProjects from "../src/default-projects-clean";

export default defineConfig({ test: { projects: catalogProjects } });
