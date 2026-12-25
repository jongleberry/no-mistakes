import { defineConfig } from "vitest/config";
import { sharedProjects } from "../src/make";

export default defineConfig({ test: { projects: ["packages/*", ...sharedProjects] } });
