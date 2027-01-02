import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

export default defineConfig(() => {
  const remix = (opts: unknown) => ({ name: "local", opts });
  return { plugins: [remix({ appDirectory: "web" })] };
});
