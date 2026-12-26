import { defineConfig } from "vitest/config";
import { unmodifiedProjects } from "../src/barrel-star-pushed";

export default defineConfig({ test: { projects: [...unmodifiedProjects] } });
