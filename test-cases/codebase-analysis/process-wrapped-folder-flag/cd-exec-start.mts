import { execSync } from "node:child_process";

execSync("cd app && exec ./start");
execSync("cd app && nohup ./start");
execSync("cd app && sudo ./start");
execSync("cd app && { ./start; }");
