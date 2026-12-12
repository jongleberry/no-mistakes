import { globSync, readdirSync } from "node:fs";
import { join } from "node:path";

const child = "cases";
const root = `${import.meta.dirname}/fixtures`;
globSync("*.json", { cwd: root });
readdirSync(join(root, "cases"));
readdirSync(`${import.meta.dirname}/fixtures/${child}`);
const suite = "cases\\nested";
readdirSync(`${import.meta.dirname}/${suite}/fixtures`);
