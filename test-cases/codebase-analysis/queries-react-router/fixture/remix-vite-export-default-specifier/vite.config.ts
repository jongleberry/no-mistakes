import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

const config = defineConfig({
  plugins: [remix({ appDirectory: "web" })],
});

export { config as default };
