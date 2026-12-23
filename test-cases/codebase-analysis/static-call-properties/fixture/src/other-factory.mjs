import { createRequire } from "./factory";

// Not Node's factory, so this `require` loads no module.
const require = createRequire(import.meta.url);
const { Setting } = require("@app/settings");

export const made = new Setting({ key: "local-factory" });
