import Default from "@app/settings";
import * as cfg from "@app/settings";
import { Setting } from "@app/settings";
const { other, ...rest } = require("@app/settings");

const Optional = cfg?.Setting;
const Asserted = cfg?.Setting!;
const Comma = (0, Setting);
let cached;
const Chained = (cached = Setting);

export function build(kind: string) {
  return [
    new Optional({ key: "optional-alias" }),
    new Asserted({ key: "optional-asserted-alias" }),
    new Comma({ key: "comma-alias" }),
    new Chained({ key: "assignment-alias" }),
    (cfg?.Setting!)({ key: "optional-asserted" }),
    new rest.Setting({ key: "rest-require" }),
    new Default[kind]({ key: "unknown-default-member" }),
    require?.("@app/settings").Setting({ key: "optional-require" }),
    new Setting({ key: cfg?.KEY }),
  ];
}
