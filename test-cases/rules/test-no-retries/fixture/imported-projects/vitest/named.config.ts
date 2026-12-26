import { defineConfig } from "vitest/config";
import { billingProjects } from "../src/billing-projects";

export default defineConfig({ test: { projects: [...billingProjects] } });
