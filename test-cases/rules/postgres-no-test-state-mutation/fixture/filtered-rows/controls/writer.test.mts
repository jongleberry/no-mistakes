import { it } from "vitest";
import { changed, escaped, optional, viaChoice, mutable, shadowed, third, opaque, published, wrong, callback, asyncFilter, computed, defaulted, optionalTest, otherMethod } from "./rows.mts";
import { missing } from "./missing.mts";

const skip = ["b"];

const copy = changed.filter(({ id }) => id === "a");
it.each(copy)("writer", row => { row.name = next; });

const kept = escaped.filter(({ id }) => id !== "b");
const alias = kept;
alias[0].name = next;
it.each(kept)("reader", ({ id }) => check(id));

it.each(optional.filter?.(({ id }) => id === "a"))("reader", ({ id }) => check(id));

const chosen = viaChoice.filter(({ id }) => id === "a");
it.each(flag ? chosen : [])("reader", ({ id }) => check(id));

let selected = mutable.filter(({ id }) => id === "a");
selected = replacement;
it.each(selected)("reader", ({ id }) => check(id));

function other(it) {
  const list = shadowed.filter(({ id }) => !skip.includes(id));
  it.each(list)("reader", ({ id }) => check(id));
}

it.each(third.filter(({ id }, i, list) => save(list)))("x", ({ id }) => check(id));

it.each(opaque.filter(({ id }) => allow(id)))("x", ({ id }) => check(id));

export const exposed = published.filter(({ id }) => id !== "a");
it.each(exposed)("reader", ({ id }) => check(id));

it.each(wrong.filter(({ id }) => skip.includes(key)))("x", ({ id }) => check(id));

it.each(callback.filter(select))("x", ({ id }) => check(id));

it.each(asyncFilter.filter(async ({ id }) => id !== "b"))("x", ({ id }) => check(id));

it.each(computed.filter(({ id }) => skip.includes(id, offset)))("x", ({ id }) => check(id));

it.each(defaulted.filter(({ id = fallback() }) => id === "a"))("x", ({ id }) => check(id));

it.each(optionalTest.filter(({ id }) => skip.includes?.(id)))("x", ({ id }) => check(id));

it.each(otherMethod.filter(({ id }) => skip.push(id)))("x", ({ id }) => check(id));

it.each(missing.filter(({ id }) => id !== "a"))("x", ({ id }) => check(id));
