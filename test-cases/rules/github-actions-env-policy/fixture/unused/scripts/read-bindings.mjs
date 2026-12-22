import process from "node:process";
import { env as importedEnv } from "node:process";
console.log(process.env.J_SCRIPT_BIND_IMPORT_PROCESS);
console.log(importedEnv.J_SCRIPT_BIND_IMPORT_ENV);
