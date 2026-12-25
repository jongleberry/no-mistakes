import { execSync } from "node:child_process";

execSync("cd packages/api && env -C app node server.mjs");
