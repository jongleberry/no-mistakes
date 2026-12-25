import { beginTransaction } from "@example/db";
import { lockItem } from "../lib/items";

export async function plain(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, options);
}

export async function spreadFirst(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, { ...options, notify: false });
}

export async function spreadLast(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, { notify: false, ...options });
}

export async function spreadMember(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx.query };
  await lockItem(id, { ...options, notify: false });
}

export async function replacedByTransaction(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: other };
  await lockItem(id, { ...options, query: tx });
}

export async function spreadVariable(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const quiet = { ...options, notify: false };
  await lockItem(id, quiet);
}

export async function closure(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const run = async () => lockItem(id, { ...options, notify: false });
  await run();
}

export async function besideAnother(id: string) {
  await using tx = await beginTransaction();
  await using audit = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, { ...options, audit });
}

export async function throughHelper(id: string) {
  await using tx = await beginTransaction();
  await forward(id, tx);
}

async function forward(id: string, tx: any) {
  const options = { query: tx };
  await lockItem(id, { ...options, notify: false });
}

export async function replacedOnOneSide(id: string, other: any, flag: boolean) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, { ...options, ...(flag ? { query: other } : {}), done() {} });
}

export async function throughRest(id: string) {
  await using tx = await beginTransaction();
  await forwardRest(id, { query: tx, label: "x" });
}

async function forwardRest(id: string, { label, ...options }: any) {
  await lockItem(id, { ...options, notify: label });
}

// A spread that sets nothing leaves the transaction in place.
export async function namedThenUndefined(id: string, notify: boolean) {
  await using tx = await beginTransaction();
  await lockItem(id, { query: tx, ...(notify ? { notify } : undefined) });
}

export async function namedThenNull(id: string, notify: boolean) {
  await using tx = await beginTransaction();
  await lockItem(id, { query: tx, ...(notify ? { notify } : null) });
}

export async function namedThenFlag(id: string, notify: boolean) {
  await using tx = await beginTransaction();
  await lockItem(id, { query: tx, ...(notify && { notify }) });
}
