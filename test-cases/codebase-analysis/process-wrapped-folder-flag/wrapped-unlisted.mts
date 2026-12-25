import { execSync } from "node:child_process";

execSync("doppler run -- pnpm -C app exec node server.mjs");
