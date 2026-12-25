import { execSync } from "node:child_process";

execSync("cd other && env -C app node server.mjs");
