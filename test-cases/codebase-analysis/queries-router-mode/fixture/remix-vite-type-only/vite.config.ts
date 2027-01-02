import type { vitePlugin as RemixPlugin } from "@remix-run/dev";
import { defineConfig } from "vite";

const noop: RemixPlugin | null = null;

export default defineConfig(() => ({
  plugins: [noop],
}));
