import { vitePlugin as remix } from "@remix-run/dev";
import { defineConfig } from "vite";

const plugins: unknown[] = [];
const count = plugins.push(remix({ appDirectory: "web" }));
void count;

export default defineConfig({ plugins });
