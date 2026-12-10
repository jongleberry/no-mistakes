import { readdirSync } from "node:fs";
import { join, normalize, resolve } from "node:path";

const raw = "assets/migrations/current/..";
readdirSync(raw);
readdirSync(normalize(raw));
readdirSync(join("assets/migrations", "current", ".."));
readdirSync(resolve(raw));
