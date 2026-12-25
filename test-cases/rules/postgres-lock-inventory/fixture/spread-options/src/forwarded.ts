// Helpers that pass an options object on in a usual way: each function lists the
// lock at the end of the chain, and no gap.
import { beginTransaction } from "@example/db";
import { lockItem } from "../lib/items";
import {
  lockInClosure,
  lockThroughArrow,
  lockThroughInput,
  lockWithCopy,
  lockWithDefaults,
  lockWithExportedDefaults,
  lockWithInput,
  lockWithNamedInput,
  lockWithSettings,
} from "../lib/forwarded";

export async function localHelper(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockLocal(id, options);
}

async function lockLocal(id: string, options: any) {
  await lockItem(id, options);
}

export async function settings(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockWithSettings(id, options);
}

export async function defaults(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockWithDefaults(id, options);
}

export async function exportedDefaults(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockWithExportedDefaults(id, options);
}

export async function copy(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockWithCopy(id, options);
}

export async function input(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockWithInput({ id, options });
}

export async function namedInput(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockWithNamedInput({ id, options });
}

export async function throughInput(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockThroughInput(id, options);
}

export async function throughArrow(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockThroughArrow(id, options);
}

export async function inClosure(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockInClosure(id, options);
}
