import { execSync } from "node:child_process";

execSync("pushd other && env -C app node server.mjs");
