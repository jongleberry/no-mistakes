import * as star from "./star";
import * as named from "./named";
import * as ordinary from "./ordinary";
import * as sets from "./sets";
export function send(name: string) {
  star[name].add("ship", {});
  named[name].add("ship", {});
  ordinary[name].add("ship");
  sets[name].add("ship");
}
import * as dispatch from "./dispatch";
import * as labels from "./labels";
export function nested(name: string) {
  dispatch[name].parcels.add("ship", {});
  labels[name].freight.add("ship");
}
