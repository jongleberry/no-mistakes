import { Setting } from "@app/settings";
import { Setting as OtherSetting } from "@app/other";
import * as other from "@app/other";
import { group } from "@app/settings";

export function fromParameter(Setting) {
  return new Setting({ key: "parameter" });
}

export function fromLocalClass() {
  class Setting {}
  return new Setting({ key: "local-class" });
}

export function fromLocalConst(registry) {
  const Setting = registry.lookup();
  return new Setting({ key: "local-const" });
}

export function fromOwnRequire(require) {
  const { Setting } = require("@app/settings");
  return new Setting({ key: "own-require" });
}

export const elsewhere = [
  new OtherSetting({ key: "other-module" }),
  new other.Setting({ key: "other-namespace" }),
  new group.Setting({ key: "member-of-named-export" }),
  deps.Setting({ key: "member-of-unknown" }),
  Setting.create({ key: "static-method" }),
];
