import { readdirSync } from "node:fs";
import { join } from "node:path";
import proc from "node:process";

const alias = proc;
alias.cwd = () => "src";
readdirSync(join(process.cwd(), "assets/migrations"));
