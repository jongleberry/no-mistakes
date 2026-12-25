import { execSync } from "node:child_process";

execSync("cd app && { ./prepare && node b.mjs; }");
