import { execSync } from "node:child_process";

execSync("npx pnpm -C $DIR exec node server.mjs");
