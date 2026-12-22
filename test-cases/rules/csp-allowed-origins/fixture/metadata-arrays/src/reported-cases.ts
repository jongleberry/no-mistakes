import {
  IMPORTED_DIRECTIVE,
  IMPORTED_FROZEN_REGISTERED,
  IMPORTED_MUTABLE_ORIGINS,
  IMPORTED_POLICY,
  IMPORTED_REGISTERED,
} from "./shared-meta";

declare const isProd: boolean;
declare const runtimePolicy: string;
declare const runtimeOrigin: string;
declare const extraDir: string;
declare const extraOrigins: string[];
declare const dynamicHost: string;
declare const dynamicVal: string;
declare const dynamicObj: Record<string, unknown>;
declare const notAnArray: string[];
declare const cfg: { origin: string };
declare const res: { setHeader(name: string, value: unknown): void };
declare const builder: { buildCsp(cfg: unknown): string };
declare const ObjectRef: { freeze(x: unknown): string[] };
declare function originsFor(dir: string): string[];
declare function freeze(x: unknown): string[];
declare function wrapPolicy(x: unknown): unknown;

const localOrigins = [runtimePolicy];
const localMeta = [
  { origin: "https://a.example", directives: ["script-src", "connect-src"] },
];
export const exportedOrigins = [runtimePolicy];

// 1. Arrays joined into a policy string (exported, local, imported mutable, frozen, filtered, typed)
export const joinedExported = ["connect-src", ...exportedOrigins].join(" ");
export const joinedLocal = ["connect-src", ...localOrigins].join(" ");
export const joinedImportedMutable = ["connect-src", ...IMPORTED_MUTABLE_ORIGINS].join(" ");
export const joinedFrozen = Object.freeze(["connect-src", ...localOrigins]).join(" ");
export const joinedFrozenFiltered = Object.freeze(["connect-src", runtimePolicy])
  .filter(Boolean)
  .join("; ");
export const joinedTyped = ["connect-src", runtimePolicy].join(" ") as string;
export const joinedStaticCond = isProd ? ["connect-src", "'self'"].join(" ") : "";
export const joinedDynFragmentCond = isProd ? ["connect-src", dynamicVal].join(" ") : "";
export const joinedTplDynCond = isProd ? `script-src ${dynamicVal}` : "";
export const joinedBinDynCond = isProd ? "script-src " + dynamicVal : "";

// 2. Directive-to-sources objects (exported, local, frozen, typed, nested, inside array beside meta)
export const exportedSourceMap = { "connect-src": ["'self'", ...extraOrigins] };
const localSourceMap = { "img-src": ["'self'"] };
export const frozenSourceMap = Object.freeze({ "script-src": ["'self'"] });
export const typedSourceMap = {
  "connect-src": ["'self'"],
} satisfies Record<string, string[]>;
export const nestedSourceMapCall = wrapPolicy({
  ignoredMethod() {},
  nested: {
    ignoredNestedMethod() {},
    "connect-src": extraOrigins,
  },
  spread: { ...{ "img-src": extraOrigins } },
  headerInside: { "Content-Security-Policy": "default-src 'self'" },
});
export const mixedSourceMapAndMeta = [
  { "connect-src": ["'self'"] },
  { origin: "https://a.example", directives: ["script-src"] },
];

// 3. Arrays passed to existing header / name-value sinks
res.setHeader("Content-Security-Policy", IMPORTED_REGISTERED);
res.setHeader("Content-Security-Policy", localMeta);
res.setHeader("Content-Security-Policy", Object.freeze(localMeta));
res.setHeader("Content-Security-Policy", [
  { origin: "https://a.example", directives: ["script-src"] },
].join("; "));
export const headerObjTyped = { "Content-Security-Policy": localMeta as readonly unknown[] };
export const headerKeyVal = { key: "Content-Security-Policy", value: localMeta };
export const headerNameVal = {
  name: "Content-Security-Policy",
  value: IMPORTED_FROZEN_REGISTERED,
};

// 4. Policy arrays by own shape, CSP-named calls/bindings, and unrecognized forms
export const policyBesideMeta = [
  "default-src 'self'",
  { origin: "https://a.example", directives: ["script-src"] },
];
export const frozenDynPolicy = Object.freeze(["default-src 'self'", runtimePolicy]);
export const typedDynPolicy = ["default-src 'self'", runtimePolicy] as const;
export const memberCspCall = builder.buildCsp({
  sources: {
    ignoredMethod() {},
    ...dynamicObj,
    "list": [originsFor("connect-src")],
  },
});
export const cspCallSpread = builder.buildCsp(...["connect-src"]);
export const cspNamedMeta = [
  { origin: "https://a.example", directives: ["script-src"] },
];
export const nonFreezeTarget = ObjectRef.freeze(["default-src 'self'"]).join(" ");
export const bareFreezeCall = freeze(["default-src 'self'"]).join(" ");
export const freezeNonArray = Object.freeze(notAnArray).join(" ");
export const elidedPolicyArray = ["default-src 'self'", , runtimePolicy];
export const spreadIntoCond = isProd ? [...extraOrigins, "connect-src 'self'"] : [];
res.setHeader("Content-Security-Policy", IMPORTED_DIRECTIVE);
export const importedPolicyWithDirective = [IMPORTED_POLICY, IMPORTED_DIRECTIVE];

// 5. Unjoined arrays starting with a known CSP directive name plus a spread or unresolved element
export const bareTemplates = [`script-src`, "connect-" + "src", extraDir];
export const dirWithRuntimeIdent = ["connect-src", runtimeOrigin];
export const joinedLaterRuntime = dirWithRuntimeIdent.join(" ");
export const dirWithSpread = ["connect-src", ...extraOrigins];
export const joinedLaterSpread = dirWithSpread.join(" ");
export const upperDirWithMember = ["CONNECT-SRC", cfg.origin];
export const lowerDirWithMember = ["img-src", cfg.origin];
export const dirWithTemplateHole = ["connect-src", `https://${dynamicHost}.example`];

void localSourceMap;
