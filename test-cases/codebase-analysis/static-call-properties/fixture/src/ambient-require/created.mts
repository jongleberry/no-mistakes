import { createRequire } from "node:module";

declare var require: NodeRequire;
var require = createRequire(import.meta.url);
const { Setting } = require("@app/settings");
export const made = new Setting({ key: "declared-and-created" });
