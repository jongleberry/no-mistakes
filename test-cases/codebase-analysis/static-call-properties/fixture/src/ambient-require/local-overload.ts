function require(id: string): unknown;
function require(id: string) {
  return registry[id];
}
const { Setting } = require("@app/settings");
export const made = new Setting({ key: "local-overload" });
