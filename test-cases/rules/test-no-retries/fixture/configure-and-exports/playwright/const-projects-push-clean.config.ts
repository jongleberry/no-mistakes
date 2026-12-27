import { defineConfig } from "@playwright/test";

const config = { projects: [{ name: "web", workers: 4, fullyParallel: true }] };
config.projects.push({ name: "extra" });

export default defineConfig(config);
