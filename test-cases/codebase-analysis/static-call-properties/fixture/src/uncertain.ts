import { Setting } from "@app/settings";
import * as cfg from "@app/settings";

let Reassigned = require("@app/settings").Setting;
Reassigned = override();
let Later;
Later = Setting;

export function build(kind: string, flag: boolean) {
  const Picked = flag ? Setting : Other;
  return [
    new Reassigned({ key: "reassigned" }),
    new Later({ key: "assigned-later" }),
    new Picked({ key: "picked" }),
    new (flag ? Setting : Other)({ key: "conditional" }),
    (flag && Setting)({ key: "logical" }),
    new cfg[kind]({ key: "dynamic-member" }),
    Setting.call(null, { key: "called" }),
    Setting.apply(null, [{ key: "applied" }]),
    cfg.Setting.bind(null, { key: "bound" }),
  ];
}

export const assigned = (cached = Setting)({ key: "assigned-callee" });
export const awaited = async () => new (await Setting)({ key: "awaited-callee" });
export const optionalComputed = (cfg?.["Setting"])({ key: "optional-computed" });
