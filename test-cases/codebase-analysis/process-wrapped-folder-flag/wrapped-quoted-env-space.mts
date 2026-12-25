import { execSync } from "node:child_process";

execSync('cross-env MSG="hello world" pnpm -C app exec node server.mjs');
