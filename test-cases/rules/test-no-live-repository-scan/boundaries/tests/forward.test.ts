import { globSync, readdirSync } from "node:fs";
import { join } from "node:path";

const list = (pattern: string) => globSync(pattern);
const bounded = (pattern: string) => globSync(pattern);
const read = (name: string) => readdirSync(name);
list("crates/**/fixtures/*.json");
bounded(join(import.meta.dirname, "sample/fixtures/**/*.json"));
read(join(import.meta.dirname, "crates/?/fixtures/data"));
const joined = (pattern: string) => globSync(pattern);
joined(join(import.meta.dirname, "crates/**/fixtures/*.json"));
const classes = (pattern: string) => globSync(pattern);
classes(join(import.meta.dirname, "crates/[ab]/fixtures/*.json"));
const braces = (pattern: string) => globSync(pattern);
braces(join(import.meta.dirname, "fixtures/{../src,ok}/**"));
const normalized = (pattern: string) => globSync(pattern);
normalized(join("scratch", "..", "fixtures", "*.json"));
const escaped = (pattern: string) => globSync(pattern);
escaped(join("fixtures", "..", "src", "*.json"));
