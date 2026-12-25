import { execSync } from "node:child_process";

execSync("time -p pnpm -C $DIR exec node server.mjs");
