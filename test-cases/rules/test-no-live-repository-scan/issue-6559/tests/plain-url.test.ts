import { globSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { dirname } from "node:path";

globSync(join(fileURLToPath(dirname(import.meta.url)), "fixtures/*.json"));
globSync([join(fileURLToPath(dirname(import.meta.url)), "fixtures/*.json")]);
