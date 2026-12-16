import { globSync } from "glob";

const defaults = { dot: true };
globSync("fixtures", { ...defaults, cwd: process.cwd() });
globSync(["fixtures"], { ...defaults, cwd: process.cwd() });

const mutable = { dot: true, matchBase: false };
mutable.matchBase = true;
globSync("fixtures", { ...mutable, cwd: process.cwd() });

declare function configure(options: object): void;
const escaped = { dot: true };
configure(escaped);
globSync("fixtures", { ...escaped, cwd: process.cwd() });
