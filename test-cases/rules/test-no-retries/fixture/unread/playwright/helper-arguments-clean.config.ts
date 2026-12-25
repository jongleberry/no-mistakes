import { defineConfig } from "@playwright/test";

const suite = (name: string, retries = 0) => ({ name, retries });

// The count is set after the call, in the project.
export default defineConfig({ projects: [{ ...suite("invoices", 2), retries: 0 }] });
