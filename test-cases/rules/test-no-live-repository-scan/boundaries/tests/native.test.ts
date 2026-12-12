import { readdirSync } from "node:fs";
import path, { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(import.meta.dirname, "fixtures");
const child = "cases";
readdirSync(join(dirname(import.meta.dirname), "fixtures"));
readdirSync(join(fileURLToPath(import.meta.url), "..", "fixtures"));
readdirSync(`${__dirname}/fixtures/${child}`);
readdirSync(`${root}/cases`);
readdirSync(path.join(__dirname, "fixtures"));
console.log(path.sep);
readdirSync(join(dirname(import.meta.dirname), "src"));
readdirSync(join(fileURLToPath(import.meta.url), "..", "src"));
readdirSync(`${__dirname}/src/${child}`);
readdirSync(`${root}/../src`);
readdirSync(`${path.resolve(__dirname, "fixtures")}/cases`);
const paths = { get: async () => root };
readdirSync(`${paths["get"]()}/cases`);
