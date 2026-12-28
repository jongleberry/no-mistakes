import { defineConfig } from "@playwright/test";
const inner = { workers: 1 };
const outer = { timeout: 5000, ...inner };
export default defineConfig({ ...outer, projects: [
  { name: "unknown", workers: getCount() },
  { name: "parallel", workers: 2 },
  { name: "external", workers: importedCount },
] });
import { importedCount } from "./worker-count.mts";
