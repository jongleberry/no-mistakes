import { defineConfig } from "@playwright/test";
import { invoices } from "../src/shared";

const suite = (name: string, options = {}) => ({ name, ...options });

// The second call passes values of another module.
export default defineConfig({ projects: [suite("orders"), suite(...invoices)] });
