import { readdirSync } from "node:fs";
import { join } from "node:path";
import proc from "node:process";

proc.cwd = () => "src";
readdirSync(join(proc.cwd(), "assets/migrations"));
