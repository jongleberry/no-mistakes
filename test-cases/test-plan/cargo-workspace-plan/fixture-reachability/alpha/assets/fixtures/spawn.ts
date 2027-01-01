import { execSync } from "node:child_process";

execSync(`env -C ${process.env.APP_DIR} node launched.mjs`);
