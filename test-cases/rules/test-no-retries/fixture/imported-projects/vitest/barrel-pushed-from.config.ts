import { defineConfig } from "vitest/config";
import { unmodifiedProjects } from "../src/barrel-pushed-from";

export default defineConfig({ test: { projects: [...unmodifiedProjects] } });
