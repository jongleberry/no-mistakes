import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";
const customPreset = () => ({ name: "custom" });
export default defineConfig({
  plugins: [remix({ presets: [customPreset()] })],
});
