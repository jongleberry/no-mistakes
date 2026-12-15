import { readdirSync } from "node:fs";
globalThis.URL = replacement;
readdirSync(new URL("./assets", import.meta.url));
