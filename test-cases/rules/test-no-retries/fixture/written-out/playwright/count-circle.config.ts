import { defineConfig } from "@playwright/test";

// Two helpers that call each other. The count is read, the circle is not.
const outer = (name: string, retries: number): object =>
  name === "orders" ? { name, retries } : inner(name, retries);
const inner = (name: string, retries: number): object =>
  name === "invoices" ? { name, retries } : outer(name, retries);

export default defineConfig({ projects: [outer("orders", 0), inner("invoices", 2)] });
