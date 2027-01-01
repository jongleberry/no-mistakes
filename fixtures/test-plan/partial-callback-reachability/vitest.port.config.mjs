import { defineConfig, loadEnv } from "vite";
import path from "node:path";
import react from "@vitejs/plugin-react";
export default defineConfig(async ({ mode }) => {
  const port = () => 3000; const p = port();
  return { server: { port: p }, test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } };
});
