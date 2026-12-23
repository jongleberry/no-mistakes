export {};
declare global {
  var require: NodeRequire;
}
const { Setting } = require("@app/settings");
export const made = new Setting({ key: "global-var" });
