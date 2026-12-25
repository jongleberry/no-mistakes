import { execSync } from "node:child_process";

execSync("timeout 10 pnpm -C $DIR exec node server.mjs");
