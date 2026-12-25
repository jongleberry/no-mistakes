import { execSync } from "node:child_process";

execSync("xvfb-run pnpm -C app exec node server.mjs");
