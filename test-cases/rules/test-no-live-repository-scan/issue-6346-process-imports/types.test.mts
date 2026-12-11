import { readdirSync } from "node:fs";
import proc from "node:process";

type ImportedProcess = typeof proc;
type GlobalProcess = typeof process;

readdirSync(proc.cwd());
readdirSync(process.cwd());
