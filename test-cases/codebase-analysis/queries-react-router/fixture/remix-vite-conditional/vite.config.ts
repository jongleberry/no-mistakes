import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

const enableRemix = Boolean(process.env.REMIX);

export default defineConfig({
  plugins: [enableRemix && remix({ appDirectory: "web" })],
});
