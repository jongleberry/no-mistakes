import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

const patterns = ["**/*.test.ts"];

export default defineConfig({
  plugins: [remix({ appDirectory: "web", ignoredRouteFiles: patterns })],
});
