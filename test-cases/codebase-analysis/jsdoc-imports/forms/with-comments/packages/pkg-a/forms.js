import User from "./user-model.js";

/** @param {import("./ledger.js").OptTarget=} entry */
export function opt(entry) { return entry; }

/** @param {...import("./ledger.js").RestTarget} entries */
export function rest(...entries) { return entries; }

/** @type {{ item: import("./ledger.js").StarTarget, meta: * }} */
export const star = { item: { c: 1 }, meta: null };

/** @type {function(import("./ledger.js").FnTarget=, ...*): import("./ledger.js").FnReturn} */
export const fn = () => ({ e: 1 });

/** @type {{ importName: string, value: * }} */
export const plain = { importName: "x", value: null };

/** @import { DescTarget } from "./ledger.js" used for balance math */
/** @type {DescTarget} */
export const desc = { f: 1 };

/**
 * @import * as nsLedger from "./ns-ledger.js"
 */
/** @type {nsLedger.MultiNsTarget} */
export const multiNs = { g: 1 };

/**
 * @import {
 *   WrappedTarget as Wrapped,
 * } from "./ledger.js"
 */
/** @type {Wrapped} */
export const wrapped = { h: 1 };

/** @enum {import("./ledger.js").EnumTarget} */
export const enumObj = {};

/**
 * @import { NextLineDesc } from "./ledger.js"
 * Shared ledger types.
 */
/** @type {NextLineDesc} */
export const nextLine = { j: 1 };

/** @param {import("./ledger.js").PostfixQEq?=} v */
export function postfixQEq(v) { return v; }

/** @param {Array.<import("./ledger.js").DotQ?>} v */
export function dotQ(v) { return v; }

/** @type import("./ledger.js").UnbracedTarget */
export const unbraced = { m: 1 };

/** @param {import("./types.js").User} dto */
export function save(dto) { return new User(dto); }
