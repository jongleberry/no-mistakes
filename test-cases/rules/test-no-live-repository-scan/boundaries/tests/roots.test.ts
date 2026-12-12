import * as fs from "node:fs";
import * as fsp from "node:fs/promises";
import { join } from "node:path";

const dirname = (_path: string) => "src";
fs.globSync("crates/**/fixtures/*.json");
fs.globSync("crates/sample/fixtures/**/*.json");
fs.readdirSync(dirname("fixtures/readme.txt"));
fs.readdirSync(join(process.argv[2], "fixtures"));
if (fsp.promises) fsp.promises.glob("src/**");
for await (const path of fsp.glob("src/**")) console.log(path);
for await (const path of fs.promises.glob("src/**")) console.log(path);
