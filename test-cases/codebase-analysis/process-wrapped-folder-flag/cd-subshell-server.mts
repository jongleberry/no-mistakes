import { execSync } from "node:child_process";

execSync("(cd app && node server.mjs)");
execSync("(cd app && node server.mjs --port 3)");
execSync("( cd app && node server.mjs )");
