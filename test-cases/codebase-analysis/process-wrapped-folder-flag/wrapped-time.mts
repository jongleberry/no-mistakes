import { execSync } from "node:child_process";

execSync("time -p pnpm -C app exec node server.mjs");
