import { execSync } from "node:child_process";

const n = 10;
execSync(`nice -n ${n} node --env-file .env server.mjs`);
