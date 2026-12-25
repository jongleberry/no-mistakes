import { execSync } from "node:child_process";

execSync("dotenv -e .env -- pnpm -C $DIR exec node server.mjs");
