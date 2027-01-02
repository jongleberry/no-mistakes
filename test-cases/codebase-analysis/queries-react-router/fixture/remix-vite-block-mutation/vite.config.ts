import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

const plugins: unknown[] = [];
if (process.env.USE_REMIX) {
  const plugin = remix({ appDirectory: "web" });
  plugins.push(plugin);
}

export default defineConfig({ plugins });
