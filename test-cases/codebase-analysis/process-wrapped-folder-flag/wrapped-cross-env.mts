import { execSync } from "node:child_process";

execSync("cross-env A=1 pnpm -C app exec node server.mjs");
