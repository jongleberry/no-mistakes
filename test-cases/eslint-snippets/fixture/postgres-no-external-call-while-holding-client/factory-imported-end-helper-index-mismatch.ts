import { beginTransaction } from "./db";
import { finalize } from "./finalize";
import { send } from "vendor-sdk";

export async function wrongArgumentPosition(otherTx: unknown) {
  await using query = await beginTransaction();
  await finalize(query, otherTx);
  await send();
}

export async function spreadBeforeTransactionArg(prefix: unknown[]) {
  await using query = await beginTransaction();
  await finalize(...prefix, query);
  await send();
}

export async function externalCallBeforeTransactionArg() {
  await using query = await beginTransaction();
  await finalize(await send(), query);
}
