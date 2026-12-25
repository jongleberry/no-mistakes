import { execSync } from "node:child_process";

execSync("dotenv -e .env -- pnpm -C app exec node server.mjs");
