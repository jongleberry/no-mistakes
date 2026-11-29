import defaultCache from "@app/cache";
import * as ns from "@app/cache";
import { cache as namedCache } from "@app/cache";
import type { cache as typeCache } from "@app/cache";

declare const mod: string;
declare const key: string;
declare const fallback: unknown;

const dynamicRequire = require(mod);
let reassignedCache = require("@app/cache").cache;
reassignedCache = fallback;
const cjsModule = require("@app/cache");
const local = {};

export const probes = {
  dynamicRequire,
  reassignedCache,
  dynamicMember: ns[key],
  bareNamespace: ns,
  typeOnly: typeCache,
  nonImport: local,
  defaultMember: ns.default,
  defaultImport: defaultCache,
  namedImport: namedCache,
  cjsModule,
  nestedNamed: namedCache.sub,
  sequenceExpr: (0, namedCache),
};
