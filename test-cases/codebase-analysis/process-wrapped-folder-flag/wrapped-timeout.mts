import { execSync } from "node:child_process";

execSync("timeout 10 pnpm -C app exec node server.mjs");
