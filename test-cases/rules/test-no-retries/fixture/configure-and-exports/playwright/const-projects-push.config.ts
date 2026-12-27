import { defineConfig } from "@playwright/test";

const config = { projects: [{ name: "web", workers: 1, fullyParallel: false }] };
config.projects.push({ name: "extra" });

export default defineConfig(config);
