import { execSync } from "node:child_process";

execSync("(cd only && node worker.mjs)");
