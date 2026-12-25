import module from "module";

const require = module.createRequire(import.meta.url);
const { Setting } = require("@app/settings");

export const made = new Setting({ key: "module-object-require" });
