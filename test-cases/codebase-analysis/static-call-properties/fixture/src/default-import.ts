import Setting from "@app/settings";
import { default as Named } from "@app/settings";
const Required = require("@app/settings");

export const all = [
  new Setting({ key: "default-import" }),
  new Named({ key: "default-named" }),
  new Required({ key: "required-module" }),
  new Setting.Setting({ key: "member-of-default" }),
];
