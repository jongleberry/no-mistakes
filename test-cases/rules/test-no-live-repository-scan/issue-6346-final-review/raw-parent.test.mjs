import { readdirSync } from "node:fs";
import { join, resolve } from "node:path";

const suffix = "assets/migrations/current/..";
const raw = `${import.meta.dirname}/${suffix}`;
readdirSync(raw);
readdirSync(join(import.meta.dirname, suffix));
readdirSync(resolve(import.meta.dirname, suffix));
