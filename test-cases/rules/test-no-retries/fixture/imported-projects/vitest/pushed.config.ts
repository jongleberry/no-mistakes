import { defineConfig } from "vitest/config";
import { pushedProjects } from "../src/pushed-projects";

export default defineConfig({ test: { projects: [...pushedProjects] } });
