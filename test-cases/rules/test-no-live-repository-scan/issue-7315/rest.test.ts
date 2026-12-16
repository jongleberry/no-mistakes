import { globSync } from "glob";

declare const options: { matchBase?: boolean; dot?: boolean };
const { matchBase, ...rest } = options;
globSync("fixtures", { ...rest, cwd: process.cwd() });

const { dot, ...other } = options;
globSync("fixtures", { ...other, cwd: process.cwd() });
globSync("fixtures", { ...options, cwd: process.cwd() });
