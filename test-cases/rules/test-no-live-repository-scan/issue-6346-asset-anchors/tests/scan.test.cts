import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";

readdirSync(join(__filename, "..", "assets/migrations"));
readdirSync(join(dirname(__filename), "..", "assets/migrations"));
