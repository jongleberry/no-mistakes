import { execSync } from "node:child_process";

execSync("dotenv -e .env -- node server.mjs");
