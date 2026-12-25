import { execSync } from "node:child_process";

const seconds = 10;
execSync(`timeout ${seconds} node --env-file .env server.mjs`);
