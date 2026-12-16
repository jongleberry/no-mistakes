import { globSync } from "glob";

declare const key: string;
globSync("fixtures", { ["matchBase"]: false, cwd: process.cwd() });
globSync("fixtures", { [key]: true, ["matchBase"]: false, cwd: process.cwd() });
globSync("fixtures", { ["matchBase"]: false, [key]: true, cwd: process.cwd() });
globSync("fixtures", { ["matchBase"]: true, cwd: process.cwd() });
