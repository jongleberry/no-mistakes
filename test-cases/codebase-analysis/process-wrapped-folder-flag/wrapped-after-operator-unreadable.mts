import { execSync } from "node:child_process";

execSync("echo ok && env -C $DIR node server.mjs");
