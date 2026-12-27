import { defineConfig } from "@playwright/test";
import projects from "../src/cjs-projects-clean.cjs";

export default defineConfig({ projects });
