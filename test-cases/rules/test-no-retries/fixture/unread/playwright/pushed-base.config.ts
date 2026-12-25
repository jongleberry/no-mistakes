import { defineConfig } from "@playwright/test";
import base from "./base-clean.config";

base.projects.push({ name: "phone", retries: 2 });

export default defineConfig({ retries: 0, projects: base.projects });
