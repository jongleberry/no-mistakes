import { readdirSync } from "node:fs";
import { join } from "node:path";

const proc = require(`node:process`);
proc.cwd = () => "src";
readdirSync(join(process.cwd(), "assets/migrations"));
