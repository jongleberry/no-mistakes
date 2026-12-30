/** @type {{ a: import("./targets.js").Braced }} */
export const braced = null;

/** @type import("./targets.js").UnbracedType */
export const unbracedType = null;

/** @this import("./targets.js").UnbracedThis */
export function unbracedThis() { return this; }

/** @enum import("./targets.js").UnbracedEnum */
export const unbracedEnum = {};

/** @type typeof import("./targets.js").UnbracedTypeof */
export const unbracedTypeof = null;

/** @type Array<import("./targets.js").UnbracedNestedType> */
export const unbracedNestedType = [];

/** @this Readonly<import("./targets.js").UnbracedNestedThis> */
export function unbracedNestedThis() { return this; }

/** @enum Record<string, import("./targets.js").UnbracedNestedEnum> */
export const unbracedNestedEnum = {};

/** @param {import("./targets.js").PostfixQ?} v */
export function postfixQ(v) { return v; }

/** @param {import("./targets.js").PostfixQEq?=} v */
export function postfixQEq(v) { return v; }

/** @param {Array.<import("./targets.js").DotQ?>} v */
export function dotQ(v) { return v; }

/** @param {?import("./targets.js").PrefixQ} v */
export function prefixQ(v) { return v; }

/** @param {import("./targets.js").PostfixBang!} v */
export function postfixBang(v) { return v; }

/** @param {!import("./targets.js").PrefixBang} v */
export function prefixBang(v) { return v; }

/** @param {import("./targets.js").PostfixEq=} v */
export function postfixEq(v) { return v; }

/** @param {...import("./targets.js").PrefixRest} v */
export function prefixRest(...v) { return v; }

/** @type {{ item: import("./targets.js").StarProp, meta: * }} */
export const starProp = null;

/** @type {Promise<*> & import("./targets.js").StarArg} */
export const starArg = null;

/** @type {Array.<import("./targets.js").ArrayAngle>} */
export const arrayAngle = null;

/** @type {import("./targets.js").OuterAngle.<import("./targets.js").InnerAngle>} */
export const outerAngle = null;

/** @type {function(import("./targets.js").FnArg=, ...*): import("./targets.js").FnRet} */
export const closureFn = null;

/** @type {import("./targets.js").UnionLeft | import("./targets.js").UnionRight | null} */
export const unionTy = null;

/** @type {typeof import("./targets.js").TypeofTarget} */
export const typeofTy = null;

/** @type {Map<string, import("./targets.js").NestedOuter<Array<import("./targets.js").NestedInner>>>} */
export const nested = null;

/** @import { SameLineDesc } from "./targets.js" same-line description */
export const sameLine = /** @type {SameLineDesc} */ (null);

/**
 * @import { NextLineDesc } from "./targets.js"
 * Shared ledger types.
 */
export const nextLine = /** @type {NextLineDesc} */ (null);

/**
 * @import { NextLineParenDesc } from "./targets.js"
 * Used for calculations (round half up).
 */
export const nextLineParen = /** @type {NextLineParenDesc} */ (null);

/**
 * @import {
 *   Wrapped as WrappedLocal,
 * } from "./targets.js"
 */
export const wrapped = /** @type {WrappedLocal} */ (null);

/** @import DefaultTarget from "./targets.js" */
export const defaultRef = /** @type {DefaultTarget} */ (null);

/**
 * @import * as ns from "./ns-target.js"
 */
export const nsRef = /** @type {ns.NamespaceTarget} */ (null);

/** @type {ns["NamespaceIndexed"]} */
export const nsIndexedRef = null;

/** @type {Array.<ns.NamespaceAngle?>} */
export const nsAngleRef = null;

/** @type {ns.NamespaceGeneric.<string>} */
export const nsGenericRef = null;

/** @type {ns.NamespaceSub.Inner["field"]} */
export const nsSubRef = "";

/** @type {`id-${ns.NamespaceTemplate}`} */
export const nsTemplateRef = "id-1";

/** @type {`idx-${ns["NamespaceTemplateIndexed"]}`} */
export const nsTemplateIndexedRef = "idx-1";

/** @type {`ty-${typeof ns.NamespaceTemplateTypeof}`} */
export const nsTemplateTypeofRef = "ty-1";

/** @param {...ns.NamespaceRest} a */
export function nsRestRef(...a) { return a; }

/** @param {... ns.NamespaceRestSpace} a */
export function nsRestSpaceRef(...a) { return a; }

/** @param {...ns.NamespaceRestOptional=} a */
export function nsRestOptionalRef(...a) { return a; }

/** @type {function(...ns.NamespaceFnRest): void} */
export const nsFnRestRef = () => {};

/** @param {?ns.NamespacePrefixQ} a */
export function nsPrefixQRef(a) { return a; }

/** @param {!ns.NamespacePrefixBang} a */
export function nsPrefixBangRef(a) { return a; }

/** @param {ns.NamespacePostfixEq=} a */
export function nsPostfixEqRef(a) { return a; }

/** @type {Array.<ns.NamespaceArrayAngle>} */
export const nsArrayAngleRef = [];

/** @type {Object.<string, ns.NamespaceObjectAngle>} */
export const nsObjectAngleRef = {};

/** @type {other.ns.NamespaceSkipped} */
export const nsSkippedRef = null;

/** @type {Array.<other.ns.NamespaceSkipped>} */
export const nsSkippedClosureRef = [];

/** @type {{ ns: string }} */
export const nsPropKey = { ns: "not-a-namespace-ref" };

/** @type {{ ns?: string, other: foo.ns }} */
export const nsOptPropKey = { other: null };

/** @import * as wholeNs from "./whole-target.js" */
/** @type {wholeNs} */
export const wholeNsRef = null;

/** @type {wholeNs[string]} */
export const wholeNsIndexRef = null;

/** @type {Array.<ns["NamespaceIndexed"]>} */
export const nsClosureIndexedRef = null;

/** @type {Array.<wholeNs>} */
export const wholeNsClosureRef = null;

/** @type {Array.<wholeNs[string]>} */
export const wholeNsClosureIndexRef = null;

/** @type {typeof wholeNs} */
export const wholeNsTypeofRef = null;

/** @type {`plain-template`} */
export const plainTemplate = "plain-template";

/** @import { Named, NamedAlias as Alias } from "./targets.js" */
export const namedRef = /** @type {Named & Alias} */ (null);

/** @import { NamedRest as RestAlias } from "./targets.js" */
/** @param {...RestAlias} items */
export function namedRestRef(...items) { return items; }

/** @import { WithClause } from "./targets.js" with { type: "json" } */
export const withClause = /** @type {WithClause} */ (null);

/** @import { WithClauseDesc } from "./targets.js" with { type: "json" } trailing note */
export const withClauseDesc = /** @type {WithClauseDesc} */ (null);

/** @type {import("./targets.js", { with: { type: "json" } }).InlineWith} */
export const inlineWith = null;

/** @type {{ importName: string, value: * }} */
export const plainNonImport = { importName: "x", value: null };

/**
 * Prose mentioning import("./targets.js").Dormant should not count.
 * @param {string} note mentions import("./targets.js").Dormant
 * @param note2 mentions import("./targets.js").Dormant
 * @returns description mentioning import("./targets.js").Dormant
 */
export function proseOnly(note) { return note; }
