import { readdirSync } from "node:fs";
import { join } from "node:path";
import proc from "node:process";

proc.chdir("src");
readdirSync(join(proc.cwd(), "assets/migrations"));
