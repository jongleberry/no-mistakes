import { defineConfig } from "vitest/config";
import base from "./shared-base.config";
import projects from "./project-list-clean.config";

// Quiet: the rule reads the list, and the project, in their own files.
export default defineConfig({ test: { projects: [...projects, base] } });
