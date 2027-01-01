import { defineConfig, loadEnv } from "vite";
import path from "node:path";
import react from "@vitejs/plugin-react";
export default defineConfig(async ({ mode }) => {
  const x = (await import("some-plugin")).default;
  return { plugins: [x()], test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } };
});
