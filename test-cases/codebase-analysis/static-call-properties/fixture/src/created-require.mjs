import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { Setting } = require("@app/settings");

export const created = new Setting({ key: "created-require" });
