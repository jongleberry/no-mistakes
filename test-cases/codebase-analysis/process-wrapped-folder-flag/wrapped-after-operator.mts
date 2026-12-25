import { execSync } from "node:child_process";

execSync("echo ok && env -C app node server.mjs");
