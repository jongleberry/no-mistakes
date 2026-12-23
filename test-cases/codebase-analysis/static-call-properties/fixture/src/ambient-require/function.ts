declare function require(id: string): any;
const { Setting } = require("@app/settings");
export const made = new Setting({ key: "declare-function" });
