import { makeClient, makeMap } from "../factory";
import { api, store } from "../client";

var joined = makeClient();
if (flag) { var joined = makeMap(); }
joined.get("/join");
var maps = makeMap();
if (flag) { var maps = makeMap(); }
maps.get("quiet");

var previous = makeClient();
var previous = previous.get("/x");
var unused = makeClient();
var unused = makeMap();
unused.get("quiet");

let counted = makeClient();
for (; flag;) { counted = new Map(); }
counted.get("/for");
let countedMap = makeMap();
for (; flag;) { countedMap = new Map(); }
countedMap.get("quiet");

let repeated = makeClient();
while (flag) { repeated = new Map(); }
repeated.get("/while");
let repeatedMap = makeMap();
while (flag) { repeatedMap = new Map(); }
repeatedMap.get("quiet");

function make() { if (flag) log(); return api; }
function makeStore() { if (flag) log(); return store; }
make().get("/imported");
makeStore().get("quiet");

import * as hidden from "../hidden";
import * as two from "../two";
import * as stores from "../stores";
export function handle(key, flag) {
  two[key].get("/two");
  hidden[key].get("quiet");
  stores[key].get("quiet");

  let captured = makeClient();
  function reset() { captured = new Map(); }
  captured.get("/captured");
  let untouched = makeMap();
  function replace() { untouched = makeClient(); }
  untouched.get("quiet");

  var possible = makeMap();
  while (flag) { var possible = makeClient(); }
  possible.get("/maybe");
  var onlyMaps = makeMap();
  while (flag) { var onlyMaps = makeMap(); }
  onlyMaps.get("quiet");
}

var reverse = makeMap();
if (flag) { var reverse = makeClient(); }
reverse.get("/reverse");
var neither = makeMap();
if (flag) { var neither = new Map(); }
neither.get("quiet");
