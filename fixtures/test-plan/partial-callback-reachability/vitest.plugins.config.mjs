import { defineConfig, loadEnv } from "vite";
import path from "node:path";
import react from "@vitejs/plugin-react";
export default defineConfig(async ({ mode }) => {
  const plugins = [react()]; if (mode === "a") plugins.push(react());
  return { plugins, test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } };
});
