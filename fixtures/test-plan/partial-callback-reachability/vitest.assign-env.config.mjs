import { defineConfig, loadEnv } from "vite";
import path from "node:path";
import react from "@vitejs/plugin-react";
export default defineConfig(async ({ mode }) => {
  process.env = { ...process.env, ...loadEnv(mode, process.cwd()) };
  return { define: { K: process.env.K }, test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } };
});
