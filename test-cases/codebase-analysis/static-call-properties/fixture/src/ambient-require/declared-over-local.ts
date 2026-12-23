const require = (id: string) => registry[id];

export namespace Loader {
  declare const require: NodeRequire;
  const { Setting } = require("@app/settings");
  export const made = new Setting({ key: "declared-over-local" });
}
