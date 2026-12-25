import { execSync } from "node:child_process";

execSync("nice -n 10 pnpm exec node server.mjs");
