import { defineConfig } from "vitest/config";
import { suiteProjects } from "../src/nested-parent";

export default defineConfig({ test: { projects: [...suiteProjects] } });
