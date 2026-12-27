import { defineConfig } from "@playwright/test";
declare function getProjects(mode?: string): { testDir: string }[];
export default defineConfig({ projects: getProjects(process.env.MODE) });
