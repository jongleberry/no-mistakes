import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

const buildRemix = () => remix({ appDirectory: "web" });

export default defineConfig({
  plugins: [buildRemix()],
});
