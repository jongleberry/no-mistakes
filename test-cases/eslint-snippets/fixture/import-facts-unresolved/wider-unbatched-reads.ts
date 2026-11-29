import { cache } from "@app/cache";
import * as ns from "@app/cache";

const namedAlias = cache;
const seqAlias = (0, require("@app/cache").cache);
var varMod = require("@app/cache");
let letCache = require("@app/cache").cache;

export async function runReads() {
  await namedAlias.get("a");
  await namedAlias.get("b");

  await seqAlias.get("a");
  await seqAlias.get("b");

  await (0, ns).cache.get("a");
  await (0, ns).cache.get("b");

  await varMod.cache.get("a");
  await varMod.cache.get("b");

  await letCache.get("a");
  await letCache.get("b");

  await require("@app/cache").get("a");
  await require("@app/cache").get("b");
  await require("@app/other-cache").get("a");
  await require("@app/other-cache").get("b");
}
