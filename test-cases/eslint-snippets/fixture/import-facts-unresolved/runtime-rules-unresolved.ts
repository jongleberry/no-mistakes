import send from "@example/transport";
import { run } from "@example/jobs";

declare const mod: string;
declare const fallback: any;
declare const request: unknown;

const dynamicCache = require(mod).cache;
let reassignedCache = require("@app/cache").cache;
reassignedCache = fallback;

const dynamicFactory = require(mod).makeAgent;
let reassignedFactory = require("@example/agents").otherAgent;
reassignedFactory = fallback;

const dynamicExpect = require(mod).expect;
let reassignedExpect = require("vitest").expect;
reassignedExpect = fallback;

export async function runChecks() {
  await dynamicCache.get("a");
  await dynamicCache.get("b");
  await reassignedCache.get("a");
  await reassignedCache.get("b");
  await send(request, { agent: dynamicFactory() });
  await send(request, { agent: reassignedFactory() });
  await dynamicExpect(run()).resolves.toBe(1);
  await reassignedExpect(run()).resolves.toBe(1);
}
