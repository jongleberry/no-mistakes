import { globSync } from "node:fs";
import { join } from "node:path";
globSync(join(__dirname, "fixtures/*.json"));
