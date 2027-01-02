import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

export default defineConfig(({ mode }) => ({
  plugins: [remix({ appDirectory: mode === "test" ? "app" : "web" })],
}));
