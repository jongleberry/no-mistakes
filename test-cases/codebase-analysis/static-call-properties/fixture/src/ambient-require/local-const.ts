const require = (id: string) => registry[id];
const { Setting } = require("@app/settings");
export const made = new Setting({ key: "local-const" });
