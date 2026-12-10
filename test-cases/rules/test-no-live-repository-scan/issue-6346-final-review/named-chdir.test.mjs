import { readdirSync } from "node:fs";
import { join } from "node:path";
import { chdir as enter } from "node:process";

enter("src");
readdirSync(join(process.cwd(), "assets/migrations"));
