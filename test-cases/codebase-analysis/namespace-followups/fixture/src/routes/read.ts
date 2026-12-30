import { imported, ordinary, wrapped, block, collection, make, shadow } from "../factories";
imported().get("/imported");
ordinary().get("ordinary");
wrapped().get("/wrapped");
block().get("/block");
collection().get("collection");
shadow(new Map()).get("shadow");
export function read() {
  let client = make();
  client.get("/let");
  var legacy = make();
  legacy.get("/var");
  const fixed = make();
  fixed.get("/const");
  let other = ordinary();
  other.get("other");
  var replaced = make();
  replaced = new Map();
  replaced.get("replaced");
}
import { forwarded, hidden, delayed } from "../factories";
forwarded().get("/forwarded");
hidden(new Map()).get("local");
delayed().get("not-a-client");
export function local(make: () => Map<string, string>) {
  let map = make();
  map.get("shadowed");
}
