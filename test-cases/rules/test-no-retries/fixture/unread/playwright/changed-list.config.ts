import { defineConfig } from "@playwright/test";

const projects = [{ name: "desktop" }];
if (process.env.CI) projects.push({ name: "ci", retries: 2 });

export default defineConfig({ retries: 0, projects });
