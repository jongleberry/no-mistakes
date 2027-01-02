import { vitePlugin as remix } from "@remix-run/dev";

const defineConfig = (cfg: { plugins: unknown[] }) => ({
  ...cfg,
  plugins: [...cfg.plugins, remix({ appDirectory: "web" })],
});

export default defineConfig({ plugins: [] });
