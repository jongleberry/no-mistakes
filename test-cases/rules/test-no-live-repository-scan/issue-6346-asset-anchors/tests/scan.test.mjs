import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

readdirSync(join(import.meta.filename, "..", "assets/migrations"));
readdirSync(join(fileURLToPath(import.meta.url), "..", "assets/migrations"));
readdirSync(join(dirname(import.meta.filename), "..", "assets/migrations"));
readdirSync(join(dirname(fileURLToPath(import.meta.url)), "..", "assets/migrations"));
readdirSync(join(dirname(dirname(import.meta.url)), "assets/migrations"));
readdirSync(join(dirname(dirname(fileURLToPath(import.meta.url))), "assets/migrations"));
