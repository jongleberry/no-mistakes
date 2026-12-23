// Exports that are really named like the function methods are direct calls.
import * as cfg from "@app/settings";
import { apply } from "@app/settings";

export const all = [
  cfg.call({ key: "export-named-call" }),
  cfg.bind({ key: "export-named-bind" }),
  apply({ key: "named-apply" }),
];
