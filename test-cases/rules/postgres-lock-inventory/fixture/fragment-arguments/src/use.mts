import { query, sql } from "@example/db";
function local(options) { return sql`SELECT id FROM members ${options.lock}`; }
const options = { lock: sql`FOR UPDATE`, page: 1 };
const aliased = options;
const holder = { aliased };
export async function argumentsAndHolders() {
  await query(local(aliased)); // GAP
  await query(local(holder.aliased)); // GAP
}

import { choice, logical, inline, plain } from "./helpers.mts";
export async function branches() {
  await query(choice()); // GAP
  await query(logical()); // GAP
  await query(inline()); // GAP
  await query(plain()); // CLEAN
}

import { computed, array, sizes } from "./helpers.mts";
export async function containers() {
  await query(computed()); // GAP
  await query(array()); // GAP
  await query(sizes()); // CLEAN
}

import { accessor, remote, pageQuery } from "./helpers.mts";
export async function dynamicProperties() {
  await query(accessor()); // GAP
  await query(remote()); // GAP
  await query(pageQuery(aliased.page)); // CLEAN
}

import { pattern, count, interpolate } from "./helpers.mts";
export async function selections() {
  await query(pattern()); // GAP
  await query(count()); // CLEAN
  await query(interpolate(({ nested: { lock: sql`FOR UPDATE` } }).nested.lock)); // GAP
}

import { keyed, rest, first, tail, defaulted } from "./helpers.mts";
export async function otherPatterns() {
  await query(keyed()); // GAP
  await query(rest()); // GAP
  await query(first()); // GAP
  await query(tail()); // GAP
  await query(defaulted()); // CLEAN
}

import { fallback, mixed } from "./helpers.mts";
export async function alternatives() {
  await query(fallback()); // GAP
  await query(mixed()); // GAP
}

import { dynamicLock, parameterLock, limit } from "./helpers.mts";
const calculated = { lock: sql`FOR UPDATE`, page: 1 + 1 };
export async function selectedValues() {
  await query(dynamicLock()); // GAP
  await query(parameterLock()); // GAP
  await query(limit(calculated.page)); // CLEAN
}

import { created, inherited, own } from "./helpers.mts";
export async function moreSelections() {
  const changed = { sibling: sql`FOR SHARE`, selected: 1 };
  changed.selected = sql`FOR UPDATE`;
  await query(interpolate(changed.selected)); // GAP
  await query(created()); // GAP
  await query(inherited()); // GAP
  await query(own()); // CLEAN
}

import { viaMethod } from "./helpers.mts";
export async function methodResult() {
  await query(viaMethod()); // GAP
}

import { identityLock, unwrappedLock } from "./helpers.mts";
export async function returnedArguments() {
  await query(identityLock()); // GAP
  await query(unwrappedLock()); // GAP
}

import { assigned, renamed, element, assignmentPage } from "./helpers.mts";
export async function assignmentTargets() {
  await query(assigned()); // GAP
  await query(renamed()); // GAP
  await query(element()); // GAP
  await query(assignmentPage()); // CLEAN
}

import { written, stillPlain, viaAlias, viaDynamic } from "./helpers.mts";
export async function afterWrites() {
  await query(written()); // GAP
  await query(stillPlain()); // CLEAN
  await query(viaAlias()); // GAP
  await query(viaDynamic()); // GAP
}

import { writtenNested } from "./helpers.mts";
export async function afterNestedWrite() {
  await query(writtenNested()); // GAP
}

import { computedPath } from "./helpers.mts";
export async function afterComputedWrite() {
  await query(computedPath()); // GAP
}

import { returned, writeOnly } from "./helpers.mts";
export async function noSibling() {
  await query(returned()); // GAP
  await query(writeOnly()); // GAP
}
