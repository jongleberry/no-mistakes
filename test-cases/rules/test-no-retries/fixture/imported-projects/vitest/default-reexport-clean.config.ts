import { defineConfig } from "vitest/config";
import catalogProjects from "../src/default-barrel-clean";

export default defineConfig({ test: { projects: [...catalogProjects] } });
