import { execSync } from "node:child_process";

execSync("cd other && env -C $DIR node server.mjs");
