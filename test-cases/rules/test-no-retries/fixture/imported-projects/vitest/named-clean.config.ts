import { defineConfig } from "vitest/config";
import { billingCleanProjects } from "../src/billing-projects-clean";

export default defineConfig({ test: { projects: [...billingCleanProjects] } });
