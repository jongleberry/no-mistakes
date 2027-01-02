import { vitePlugin as remix } from "@remix-run/dev";

export default function config() {
  return {
    plugins: [remix({ appDirectory: "web" })],
  };
}
