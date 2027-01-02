import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

let plugin: unknown = null;
plugin = remix({ appDirectory: "web" });

export default defineConfig({
  plugins: [plugin],
});
