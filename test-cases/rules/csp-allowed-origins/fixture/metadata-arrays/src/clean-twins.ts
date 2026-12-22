import {
  IMPORTED_DIRECTIVE,
  IMPORTED_DIRECTIVES,
  IMPORTED_FROZEN_REGISTERED,
  IMPORTED_REGISTERED,
  IMPORTED_STATIC_ORIGINS,
  type OriginMeta,
} from "./shared-meta";

declare const isProd: boolean;
declare const runtimeOrigin: string;
declare const extraOrigins: string[];
declare const dynamicSep: string;
declare const res: { setHeader(name: string, value: string | readonly string[]): void };
declare function logValue(value: unknown): void;
declare function isCspEnabled(env: string): boolean;

export const policy = "default-src 'self'; connect-src https://a.example";

// Clean metadata arrays: exported, local, imported, frozen, typed
export const exportedMeta = [
  { origin: "https://a.example", directives: ["script-src", "connect-src"] },
];
const localMeta = [
  { origin: "https://a.example", directives: ["img-src", "connect-src"] },
];
export const importedMetaSpread = [
  ...IMPORTED_REGISTERED,
  { origin: "https://a.example", directives: [IMPORTED_DIRECTIVE] },
];
export const importedDirectiveList = [IMPORTED_DIRECTIVE, "script-src"];
export const importedDirectivesJoin = IMPORTED_DIRECTIVES.join(", ");
export const frozenMeta = Object.freeze([
  Object.freeze({
    origin: "https://a.example",
    directives: Object.freeze(["script-src", "connect-src"]),
  }),
]);
export const importedFrozenMeta = IMPORTED_FROZEN_REGISTERED;
export const typedAnnotationMeta: readonly OriginMeta[] = [
  { origin: "https://a.example", directives: ["script-src", "connect-src"] },
];
export const typedAsConstMeta = [
  { origin: "https://a.example", directives: ["script-src", "connect-src"] },
] as const;
export const typedSatisfiesMeta = [
  { origin: "https://a.example", directives: ["script-src", "connect-src"] },
] satisfies readonly OriginMeta[];
export const nestedPlainObj = {
  items: [{ origin: "https://a.example", directives: ["script-src"] }],
};

// Bare directive conditionals, logicals, non-CSP calls, and metadata directive arrays
export const bareDirectiveCond = isProd ? "script-src" : IMPORTED_DIRECTIVE;
export const directiveNamesAlone = ["script-src", "connect-src"];
export const dirFirstLiteralOnly = ["connect-src", "'self'", "https://a.example"];
const dirFirstLiteralParts = ["connect-src", "'self'", "https://a.example"];
export const joinedLiteralParts = dirFirstLiteralParts.join(" ");
export const dirNotFirstRuntime = [runtimeOrigin, "connect-src"];
export const dirNotFirstSpread = ["https://a.example", "connect-src", ...extraOrigins];
export const metaCond = isProd
  ? [{ origin: "https://a.example", directives: ["script-src"] }]
  : [];
export const metaLogical = isProd && [
  { origin: "https://a.example", directives: ["connect-src"] },
];
export const includesDirective = importedDirectiveList.includes("connect-src");
logValue(["script-src", "connect-src"].join(", "));
export const bareJoinDefault = ["script-src", "connect-src"].join();
export const bareJoinExplicit = ["script-src", "connect-src"].join(", ");
export const bareJoinCond = isProd ? ["script-src", "connect-src"].join(", ") : "";
export const objArrayJoin = [
  { origin: "https://a.example", directives: ["script-src"] },
].join(", ");
export const metaInTemplate = `count: ${[{ origin: "https://a.example", directives: ["script-src"] }]}`;
export const metaInConcat = "prefix:" + [{ origin: "https://a.example", directives: ["script-src"] }];
export const bareTemplateInCond = isProd ? `script-src` : `connect-src`;
export const bareStaticConcatInCond = isProd ? "script-" + "src" : "img-" + "src";
export const nonAddBinaryInCond = isProd ? 1 - 2 : 0;
export const joinTwoArgsIgnored = ["label", "value"].join(", ", "extra");
export const joinDynSepIgnored = ["label", "value"].join(dynamicSep);
export const optionalJoinIgnored = ["label", "value"]?.join(", ");
export const freezeTwoArgsIgnored = Object.freeze(["script-src"], ["connect-src"]);
export const otherFreezeIgnored = logValue({
  items: Object.freeze(["script-src", "connect-src"]),
});
export const flagEnabled = isCspEnabled("prod");

// Clean policy twins: statically joined policy arrays & existing sinks
export const exportedJoinedPolicy = ["default-src 'self'", "connect-src https://a.example"].join(
  "; ",
);
export const localImportedJoinedPolicy = [
  "connect-src",
  "'self'",
  ...IMPORTED_STATIC_ORIGINS,
].join(" ");
export const frozenJoinedPolicy = Object.freeze([
  "connect-src",
  "'self'",
  "https://a.example",
]).join(" ");
export const typedJoinedPolicy = [
  "default-src 'self'",
  "connect-src https://a.example",
] as const;
res.setHeader("Content-Security-Policy", [
  "default-src 'self'",
  "connect-src https://a.example",
]);
export const headerKeyValueStatic = {
  key: "Content-Security-Policy",
  value: ["default-src 'self'", "connect-src https://a.example"],
};
export const headerNameValueStatic = {
  name: "Content-Security-Policy",
  value: ["default-src 'self'", "connect-src https://a.example"] as const,
};
export const mixedStaticHeaderAndMeta = [
  { "Content-Security-Policy": "default-src 'self'; connect-src https://a.example" },
  { origin: "https://a.example", directives: ["script-src"] },
];
export const frozenStaticPolicyArray = Object.freeze([
  "default-src 'self'",
  "connect-src https://a.example",
]);
export const keepLocalMetaUsed = localMeta;
