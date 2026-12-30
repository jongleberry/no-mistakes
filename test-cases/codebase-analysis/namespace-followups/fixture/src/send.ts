import * as queues from "./barrel";
import * as masked from "./masked";
import * as plain from "./plain";
export function send(name: string) {
  queues[name].add("ship", {});
  masked[name].add("masked", {});
  plain[name].add("ordinary", {});
}
import * as shadowed from "./shadow";
import * as unrelated from "./unrelated";
export function controls(name: string) {
  shadowed[name].add("shadowed", {});
  unrelated[name].add("unrelated", {});
}
masked.parcels.labels.add("label");
