import { execSync } from "node:child_process";

execSync('concurrently "cross-env PORT=1 pnpm -C app dev" "node server.mjs --port 3000"');
