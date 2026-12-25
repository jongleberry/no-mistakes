import { execSync } from "node:child_process";

execSync("npx pnpm -C app exec node server.mjs");
