import { readdirSync } from "node:fs";
import process, { default as nodeProcess } from "node:process";
import * as processNamespace from "process";

readdirSync(process.cwd());
readdirSync(nodeProcess.cwd());
readdirSync(processNamespace.cwd());
