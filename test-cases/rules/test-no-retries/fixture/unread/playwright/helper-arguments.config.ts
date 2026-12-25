import { defineConfig } from "@playwright/test";

const suite = (name: string, retries = 0) => ({ name, retries });

export default defineConfig({ projects: [suite("orders"), suite("invoices", 2)] });
