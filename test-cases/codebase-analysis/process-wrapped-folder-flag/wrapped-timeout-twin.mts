import { execSync } from "node:child_process";

execSync("timeout 0.5s pnpm exec node server.mjs");
