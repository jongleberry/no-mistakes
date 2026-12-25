import { execSync } from "node:child_process";

execSync("nice -n 10 pnpm -C app exec node server.mjs");
