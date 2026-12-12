import { cpSync, promises, readdirSync } from "node:fs";
import * as direct from "node:fs/promises";

direct.readdir(import.meta.dirname);
promises.readdir(import.meta.dirname);
direct.promises.readdir(import.meta.dirname);
cpSync(new URL("./assets", import.meta.url), "copy", { recursive: true });
readdirSync(new URL("./assets", import.meta.url), { recursive: false });
import.meta.glob("/fixtures/*.txt");
import.meta.glob("./fixtures/*.txt");
import.meta.glob("assets/*.txt", { base: "./" });
import.meta.glob("./assets/*.txt", { base: "./" });
import { globSync } from "fs-extra";
globSync("assets/*.txt", { cwd: import.meta.dirname });
