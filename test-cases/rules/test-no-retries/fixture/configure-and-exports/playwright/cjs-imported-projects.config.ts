import { defineConfig } from "@playwright/test";
import projects from "../src/cjs-projects-mutated.cjs";

export default defineConfig({ projects });
