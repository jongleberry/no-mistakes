import { execSync } from "node:child_process";

execSync("doppler run -- pnpm -C $DIR exec node server.mjs");
