import { beginTransaction, query } from "@example/db";
import { archiveItem, lockItem } from "../lib/items";

export async function plain(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, options);
}

export async function spreadFirst(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, { ...options, notify: false });
}

export async function spreadLast(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, { notify: false, ...options });
}

export async function spreadDefaults(id: string, notify: boolean) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const defaults = { notify: false };
  await archiveItem(id, { ...options, ...defaults });
  await archiveItem(id, { ...options, ...(notify ? { notify } : {}) });
  await archiveItem(id, { ...options, ...(notify && { notify }) });
}

export async function spreadVariable(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const quiet = { ...options, notify: false };
  await archiveItem(id, quiet);
}

// `lockItem` gets another executor, so its lock is not taken in `tx`.
export async function replaced(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const replacement = { query: other };
  await lockItem(id, { ...options, query: other });
  await lockItem(id, { ...options, ...replacement });
}

export async function replacedInHelper(id: string, other: any) {
  await using tx = await beginTransaction();
  await forwardOther(id, { query: tx }, other);
}

async function forwardOther(id: string, options: any, other: any) {
  await lockItem(id, { ...options, query: other });
}

export async function executor(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await query("SELECT id FROM items WHERE id = $1", [id], { ...options, notify: false });
}
