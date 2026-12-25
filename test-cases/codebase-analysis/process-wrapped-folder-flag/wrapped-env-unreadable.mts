import { execSync } from "node:child_process";

execSync("env A=1 pnpm -C $DIR exec node server.mjs");
