import { beginTransaction } from "@example/db";
import { withDefaults } from "options";
import { archiveItem, archiveNested } from "../lib/items";

export async function unreadAfter(id: string, extra: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, { ...options, ...extra });
}

export async function unreadChoice(id: string, extra: any, notify: boolean) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, { ...options, ...(notify ? extra : {}) });
}

export async function unreadCall(id: string) {
  await using tx = await beginTransaction();
  await archiveItem(id, { ...withDefaults(tx), notify: false });
}

export async function computedAfter(id: string, key: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, { ...options, [key]: other });
}

export async function reassignable(id: string) {
  await using tx = await beginTransaction();
  let options = { query: tx };
  await archiveItem(id, { ...options, notify: false });
}

export async function unknownCallee(id: string, run: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await run(id, { ...options, notify: false });
}

export async function unknownPosition(ids: string[]) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(...ids, { ...options, notify: false });
}

export async function calledField() {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const quiet = { ...options, notify: false };
  await quiet.query("SELECT id FROM items FOR UPDATE");
}

export async function calledPlainField() {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await options.query("SELECT id FROM items FOR UPDATE");
}

// The helper may be missing, so an optional call is not read.
async function optionalCall(id: string, query: any) {
  const options = { query };
  await archiveItem?.(id, options);
}

export async function callsOptional(id: string) {
  await using tx = await beginTransaction();
  await optionalCall(id, tx);
}

// `extra` or `key` may put another executor in the place of `tx`.
export async function namedThenSpread(id: string, extra: any) {
  await using tx = await beginTransaction();
  await archiveItem(id, { query: tx, ...extra });
}

export async function namedThenKey(id: string, key: string, other: any) {
  await using tx = await beginTransaction();
  await archiveItem(id, { query: tx, [key]: other });
}

export async function heldThenSpread(id: string, extra: any) {
  await using tx = await beginTransaction();
  await archiveNested(id, { queryOptions: { query: tx }, ...extra });
}

async function spreadInHelper(id: string, query: any, extra: any) {
  await archiveItem(id, { query, ...extra });
}

async function keyInHelper(id: string, query: any, key: string) {
  await archiveItem(id, { query, [key]: null });
}

export async function callsHelpers(id: string, key: string, extra: any) {
  await using tx = await beginTransaction();
  await spreadInHelper(id, tx, extra);
  await keyInHelper(id, tx, key);
}

// This `undefined` is a parameter, so it can hold a `query`.
export async function namedUndefined(id: string, notify: boolean, undefined: any) {
  await using tx = await beginTransaction();
  await archiveItem(id, { query: tx, ...(notify ? { notify } : undefined) });
}

export async function localUndefined(id: string, extra: any) {
  await using tx = await beginTransaction();
  const undefined = extra;
  await archiveItem(id, { query: tx, ...undefined });
}
