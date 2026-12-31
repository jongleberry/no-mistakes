import * as groupedImport from "./grouped";
import { jobs, sets } from "./namespaces";
export function dispatch(name) {
  jobs[name].add("unknown", {});
  sets[name].add("quiet");
}
const grouped = require("./grouped");
export function nested(key) {
  grouped[key].add("quiet", {});
  groupedImport[key].add("quiet", {});
  grouped.jobs[key].add("nested", {});
  grouped.sets[key].add("quiet", {});
  grouped[key].mail.add("deep", {});
  const plain = require("./plain");
  plain[key].mail.add("quiet", {});
}
