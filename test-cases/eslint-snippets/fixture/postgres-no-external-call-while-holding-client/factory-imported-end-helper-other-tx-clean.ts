import { beginTransaction } from "./db";
import { finalize } from "./finalize";
import { send } from "vendor-sdk";

export async function bothTransactionsFinalized() {
  await using first = await beginTransaction();
  await using second = await beginTransaction();
  await finalize(first);
  await finalize(second);
  await send();
}

export async function aliasFinalized() {
  await using query = await beginTransaction();
  const alias = query;
  await finalize(alias);
  await send();
}

export async function innerAndOuterFinalized() {
  await using query = await beginTransaction();
  {
    await using query = await beginTransaction();
    await finalize(query);
  }
  await finalize(query);
  await send();
}

export async function finalizeBeforeSendArg() {
  await using query = await beginTransaction();
  await send(await finalize(query));
}
