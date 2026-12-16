import { globSync } from "glob";

declare const key: string;
globSync("fixtures", { ["matchBase"]: false, cwd: process.cwd() });
globSync("fixtures", { [key]: true, ["matchBase"]: false, cwd: process.cwd() });
globSync("fixtures", { ["matchBase"]: false, [key]: true, cwd: process.cwd() });
globSync("fixtures", { ["matchBase"]: true, cwd: process.cwd() });
globSync("fixtures", { ["meta.tag"]: true, matchBase: false, cwd: process.cwd() });
globSync("fixtures", { ["__proto__"]: true, matchBase: false, cwd: process.cwd() });
