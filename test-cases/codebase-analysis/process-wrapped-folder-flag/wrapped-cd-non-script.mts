import { execSync } from "node:child_process";

execSync("cd web && eslint .");
execSync("cd web && rm -rf ./dist");
execSync("cd web && cat package.json");
