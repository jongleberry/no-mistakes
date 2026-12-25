import { defineConfig } from "@playwright/test";

const suite = (name: string) => ({ name, testDir: name });

export default defineConfig({ projects: [suite("orders")].concat(suite("invoices"), []) });
