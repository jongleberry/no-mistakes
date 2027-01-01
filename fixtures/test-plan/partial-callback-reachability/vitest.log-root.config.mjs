import { defineConfig, loadEnv } from "vite";
import path from "node:path";
import react from "@vitejs/plugin-react";
export default defineConfig(async ({ mode }) => {
  console.log(mode); const root = path.join(process.cwd(), "x");
  return { define: { root }, test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } };
});
