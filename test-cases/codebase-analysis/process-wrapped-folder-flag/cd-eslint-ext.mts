import { execSync } from "node:child_process";

execSync("cd web && eslint --ext .ts .");
execSync("cd web && eslint --ext .js,.jsx .");
