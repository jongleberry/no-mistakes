import { execSync } from "node:child_process";

execSync("time -p pnpm exec node server.mjs");
