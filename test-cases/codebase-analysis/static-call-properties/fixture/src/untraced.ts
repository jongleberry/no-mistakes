// Forms one file does not trace to the module: none of these is a row.
import { Setting } from "@app/settings";
import { createRequire } from "node:module";
import { Setting as Barrel } from "./barrel";

const load = createRequire(import.meta.url);
const Loaded = load("@app/settings").Setting;
const FromModule = module.require("@app/settings").Setting;
const Bound = Setting.bind(null);
const registry = { Setting };
let FromList;
[FromList] = [Setting];

class Holder {
  static Kept = Setting;
  Own = Setting;
  run() {
    return new this.Own({ key: "instance-field" });
  }
}

export function fromParameter(Given = Setting) {
  return new Given({ key: "default-parameter" });
}

for (const Each of [Setting]) {
  new Each({ key: "loop" });
}

import("@app/settings").then((loaded) => new loaded.Setting({ key: "then" }));

export const all = [
  new Barrel({ key: "re-export" }),
  new Loaded({ key: "other-loader-name" }),
  new FromModule({ key: "module-require" }),
  new Bound({ key: "bound" }),
  new registry.Setting({ key: "local-object" }),
  new FromList({ key: "array-element" }),
  new Holder.Kept({ key: "static-field" }),
  Reflect.apply(Setting, null, [{ key: "reflect-apply" }]),
];
