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

export function replacements(maps, other, flag) {
  var changed = make();
  var changed = new Map();
  changed.get("map");
  var declared = make();
  for (var declared of maps) declared.get("map");
  var assigned = make();
  for (assigned of maps) assigned.get("map");
  var key = make();
  for (var key in maps) key.get("key");
  var index = make();
  for (index in maps) index.get("key");
  var client = make();
  ({ client } = other);
  client.get("map");
  var element = make();
  [element] = maps;
  element.get("map");
  var kept = make();
  var kept;
  kept.get("/kept");
  var hoisted = make();
  function hoisted() {}
  hoisted.get("/hoisted");
  var conditional = make();
  if (flag) {
    var conditional = new Map();
    conditional.get("map");
  }
  conditional.get("/maybe");
}
import { getWrapped, relay, relayMap } from "../relay";
getWrapped().get("/uncertain");
relay().get("/relay");
relayMap().get("map");

export function branches(flag, maps) {
  var maybe = make();
  if (flag) {
    var maybe = new Map();
  } else {
    maybe.get("/else");
  }
  maybe.get("/after");
  var current = make();
  for (let current of maps) current.get("local");
  current.get("/outer");
  for (current of maps) current.get("map");
  current.get("/possibly-empty");
}
