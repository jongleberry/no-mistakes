import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

const plugins: unknown[] = [];

function add() {
  plugins.push(remix({ appDirectory: "web" }));
}

add();

export default defineConfig({ plugins });
