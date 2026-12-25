import Setting from "@app/settings";
import * as cfg from "@app/settings";
const Required = require("@app/settings");

export const all = [
  Setting.call(null, { key: "default-call" }),
  Setting.apply(null, [{ key: "default-apply" }]),
  Setting.bind(null, { key: "default-bind" }),
  Required.call(null, { key: "require-call" }),
  Required.apply(null, [{ key: "require-apply" }]),
  Required.bind(null, { key: "require-bind" }),
  Setting["call"](null, { key: "computed-call" }),
  Setting?.call(null, { key: "optional-call" }),
  cfg.Setting["apply"](null, [{ key: "computed-apply" }]),
];
