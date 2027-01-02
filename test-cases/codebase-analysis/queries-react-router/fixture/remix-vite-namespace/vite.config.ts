import * as remixDev from "@remix-run/dev";
import { defineConfig as makeConfig } from "vite";

export default makeConfig({
  plugins: [remixDev.vitePlugin({ appDirectory: "web" })],
});
